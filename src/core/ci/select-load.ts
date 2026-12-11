import { readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { onFirstParentLine } from "../shared/choose.js";
import { fetchExport } from "../shared/fetch.js";
import { failureOf, type GitAnswer, gitCall, networkEnv, textOf } from "../shared/git.js";
import { EXPORT_NAME, isSha, refOf, remoteExports } from "../shared/refs.js";
import { decodeBundle, type ResultsBundle } from "../store/transfer-bundle.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { LoadedExport } from "./select.js";
import {
  CONFIG_FILE,
  type Comparison,
  type ConfigAt,
  carryComparison,
  commitComparison,
  parseConfig,
  type ToTree,
} from "./select-compare.js";
import type { SelectGitOptions } from "./select-git.js";
import { carryStateOf, type ExportSummary, isCarryExport } from "./select-types.js";

/*
 * Spec 018 D37 (row 018-91): `ci select`'s exports. `--export` files, refs
 * and commits, or the nearest results ref of the first-parent walk, here or
 * fetched from the remote; each held to D14's checks when it came from a
 * ref, then compared with `--to` by commit diff or `carryState`.
 */

export const LOCAL_TIMEOUT_MS = 60_000;
export const NETWORK_TIMEOUT_MS = 30_000;

export const git = (root: AbsolutePath, args: readonly string[]) =>
  gitCall(root, args, { timeoutMs: LOCAL_TIMEOUT_MS });

export async function commitOf(root: AbsolutePath, rev: string): Promise<string | null> {
  if (rev.startsWith("-")) return null;
  const sha = textOf(await git(root, ["rev-parse", "--verify", "--quiet", `${rev}^{commit}`]));
  return sha === null || sha === "" ? null : sha;
}

export async function blobText(
  root: AbsolutePath,
  oid: string | undefined,
): Promise<string | null> {
  if (oid === undefined) return null;
  const blob = await git(root, ["cat-file", "blob", oid]);
  return blob.code === 0 ? blob.stdout.toString("utf8") : null;
}

/** `squeal.config.json` at `commit`. */
export async function configAt(root: AbsolutePath, commit: string): Promise<ConfigAt> {
  const listed = await git(root, ["ls-tree", "-z", commit, "--", CONFIG_FILE]);
  if (listed.code !== 0) return { invalid: failureOf(listed, LOCAL_TIMEOUT_MS) };
  const oid = listed.stdout.toString("utf8").split("\t")[0]?.split(" ")[2];
  if (oid === undefined) return { config: null };
  const text = await blobText(root, oid);
  return text === null ? { invalid: `cannot read ${CONFIG_FILE} at ${commit}` } : parseConfig(text);
}

export async function remoteOf(root: AbsolutePath): Promise<string | null> {
  const names = (textOf(await git(root, ["remote"])) ?? "").split("\n").filter(Boolean);
  return names.includes("origin") ? "origin" : (names[0] ?? null);
}

export interface LoadContext {
  readonly root: AbsolutePath;
  readonly options: SelectGitOptions;
  readonly tree: ToTree;
  readonly base: string | null;
  /** First parents from the merge base, nearest first. */
  readonly line: readonly string[];
  readonly prefix: string;
  readonly warnings: string[];
  readonly fallback: string[];
}

/** The nearest commit of the walk with a results ref here or on the remote, fetched if remote. */
export async function discover(ctx: LoadContext): Promise<LoadedExport | null> {
  const { root, prefix } = ctx;
  const listed = await git(root, ["for-each-ref", "--format=%(refname)", `${prefix}/`]);
  const local = new Set(
    (textOf(listed) ?? "")
      .split("\n")
      .filter((ref) => ref.startsWith(`${prefix}/`))
      .map((ref) => ref.slice(prefix.length + 1)),
  );
  const remote = await remoteOf(root);
  let remoteRefs: ReadonlyMap<string, string> = new Map();
  if (remote !== null) {
    const env = await networkEnv(root);
    const answer = await remoteExports(root, remote, prefix, {
      timeoutMs: NETWORK_TIMEOUT_MS,
      env,
    });
    if (answer instanceof Map) remoteRefs = answer;
    else
      ctx.warnings.push(
        `cannot list ${prefix}/* on ${remote} (${failureOf(answer as GitAnswer, NETWORK_TIMEOUT_MS)})`,
      );
  }
  const commit = ctx.line.find((c) => local.has(c) || remoteRefs.has(c));
  if (commit === undefined) return null;
  return loadRef(ctx, refOf(prefix, commit), remote, remoteRefs.get(commit) ?? null);
}

/** `--export`: a file when one is at the path, a commit as its results ref, else a ref. */
export async function loadGiven(ctx: LoadContext, spec: string): Promise<LoadedExport> {
  const file = resolve(ctx.options.cwd, spec);
  let isFile = false;
  try {
    isFile = statSync(file).isFile();
  } catch {}
  if (isFile) {
    let bundle: ResultsBundle | string;
    try {
      bundle = decodeBundle(readFileSync(file));
    } catch (error) {
      bundle = `cannot read it (${(error as Error).message})`;
    }
    if (typeof bundle === "string") return ignored(spec, bundle);
    return compared(ctx, bundle, spec);
  }
  if (spec.startsWith("-")) return ignored(spec, "neither a file nor a ref");
  const ref = isSha(spec) ? refOf(ctx.prefix, spec) : spec;
  return loadRef(ctx, ref, await remoteOf(ctx.root), null);
}

function ignored(source: string, why: string, bundle?: ResultsBundle): LoadedExport {
  const summary: ExportSummary = {
    commit: bundle?.header.commit ?? null,
    source,
    squealVersion: bundle?.header.squealVersion ?? null,
    keyFormat: bundle?.header.keyFormat ?? null,
    distance: null,
    ignored: why,
  };
  return { summary, bundle: null, comparison: null };
}

/** A results ref's export, fetched from `remote` when not here, held to D14's checks. */
async function loadRef(
  ctx: LoadContext,
  ref: string,
  remote: string | null,
  listedOid: string | null,
): Promise<LoadedExport> {
  const { root } = ctx;
  let bytes: Buffer | null = null;
  const here = await git(root, ["cat-file", "blob", `${ref}:${EXPORT_NAME}`]);
  if (here.code === 0) bytes = here.stdout;
  else if (remote !== null) {
    const env = await networkEnv(root);
    let oid = listedOid;
    if (oid === null) {
      const listed = textOf(
        await gitCall(root, ["ls-remote", remote, ref], { timeoutMs: NETWORK_TIMEOUT_MS, env }),
      );
      oid = listed?.split("\t")[0] ?? null;
    }
    if (oid !== null && isSha(oid)) {
      const fetched = await fetchExport(root, remote, ref, oid, {
        timeoutMs: NETWORK_TIMEOUT_MS,
        env,
      });
      if (Buffer.isBuffer(fetched)) bytes = fetched;
      else return ignored(ref, `fetch failed (${fetched.failed})`);
    }
  }
  if (bytes === null) return ignored(ref, `no ${EXPORT_NAME} under ${ref} here or on the remote`);
  const bundle = decodeBundle(bytes);
  if (typeof bundle === "string") return ignored(ref, bundle);
  // D14: a results ref holds the export of the commit it is named by, on the base's first-parent line.
  const named = ref.split("/").at(-1) ?? "";
  const commit = bundle.header.commit;
  if (!isSha(named) || commit !== named) {
    return ignored(
      ref,
      `its export is of ${String(commit).slice(0, 8)}, not of the commit the ref names`,
      bundle,
    );
  }
  if (isCarryExport(bundle)) return ignored(ref, "a carry export under a results ref", bundle);
  if (ctx.base === null)
    return ignored(ref, "no base to check its first-parent line against", bundle);
  if (!(await onFirstParentLine(root, ctx.base, commit))) {
    return ignored(ref, "its commit is not on the base's first-parent line", bundle);
  }
  return compared(ctx, bundle, ref);
}

/** The export compared with `--to`: by commit diff, else through `carryState`. */
async function compared(
  ctx: LoadContext,
  bundle: ResultsBundle,
  source: string,
): Promise<LoadedExport> {
  const { root, tree } = ctx;
  const commit = bundle.header.commit;
  const carry = isCarryExport(bundle);
  const distance = commit === null ? -1 : ctx.line.indexOf(commit);
  const summary: ExportSummary = {
    commit,
    source,
    squealVersion: bundle.header.squealVersion,
    keyFormat: bundle.header.keyFormat,
    distance: distance === -1 ? null : distance,
    ...(carry ? { carry: true as const } : {}),
  };
  const readable = commit !== null && (await commitOf(root, commit)) === commit;
  if (readable) {
    const args = ["diff-tree", "-r", "--no-renames", "--name-status", "-z", commit, tree.commit];
    const diff = await git(root, args);
    if (diff.code === 0) {
      const comparison: Comparison = commitComparison(
        statuses(diff.stdout),
        await configAt(root, commit),
        tree,
      );
      return { summary, bundle, comparison };
    }
    ctx.warnings.push(`cannot diff ${commit.slice(0, 8)} (${failureOf(diff, LOCAL_TIMEOUT_MS)})`);
  }
  const state = carryStateOf(bundle);
  if (state !== null) {
    return {
      summary: { ...summary, viaCarryState: true },
      bundle,
      comparison: carryComparison(state, tree),
    };
  }
  if (!carry && !ctx.fallback.includes("shallow-history")) ctx.fallback.push("shallow-history");
  return {
    summary: { ...summary, ignored: carry ? "export-commit-unavailable" : "shallow-history" },
    bundle,
    comparison: null,
  };
}

/** `--name-status -z`: status, path, status, path. */
function statuses(out: Buffer): Map<RelativePath, string> {
  const parts = out.toString("utf8").split("\0");
  const map = new Map<RelativePath, string>();
  for (let i = 0; i + 1 < parts.length; i += 2) {
    const status = parts[i] as string;
    if (status === "") break;
    map.set(parts[i + 1] as string, status.charAt(0));
  }
  return map;
}
