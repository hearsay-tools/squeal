import { readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { compilesInputGlobs } from "../daemon/policy.js";
import { isRecord } from "../fs/json.js";
import { globToRegExp } from "../keys/glob.js";
import { failureOf, gitCall, textOf } from "../shared/git.js";
import { DEFAULT_SHARED_REF, EXPORT_NAME, isSha, refOf } from "../shared/refs.js";
import { decodeBundle, type ResultsBundle } from "../store/transfer-bundle.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { PolicyInputs } from "../types/policy.js";
import {
  type Candidate,
  CONFIG_FILE,
  exportGuard,
  guardMatcher,
  ignoreMatcher,
  judge,
  type ProofReport,
  verdict,
} from "./proof.js";

/*
 * Spec 018 D41: `squeal ci proof`'s reads of the repository. No network: the
 * workflow fetches the `--against` commits; a commit or results ref missing
 * here is skipped. Every read is of a commit, never of the working tree.
 */

/** Each git call's kill timer. */
const GIT_TIMEOUT_MS = 60_000;

export interface ProofOptions {
  readonly root: AbsolutePath;
  /** Where relative `--export` files are; the command's working directory. */
  readonly cwd: string;
  readonly head: string;
  readonly against: readonly string[];
  /** `--ignore` globs, already validated. */
  readonly ignore: readonly string[];
  /** `--no-config-ignore`: leave `ci.proof.ignore` out. */
  readonly configIgnore: boolean;
  /** `--export` files or refs. */
  readonly exports: readonly string[];
}

/** What `ci proof` needs of `squeal.config.json` at one commit. */
interface ProofConfig {
  readonly inputs: PolicyInputs;
  readonly ignore: readonly string[];
  readonly sharedRef: string;
  readonly warnings: readonly string[];
}

async function git(root: AbsolutePath, args: readonly string[]) {
  return gitCall(root, args, { timeoutMs: GIT_TIMEOUT_MS });
}

/** The commit `rev` names, or `null` when this clone does not have it. */
export async function commitOf(root: AbsolutePath, rev: string): Promise<string | null> {
  if (rev.startsWith("-")) return null;
  return textOf(await git(root, ["rev-parse", "--verify", "--quiet", `${rev}^{commit}`]));
}

/**
 * `squeal.config.json` at `commit`, or why it cannot guard: a config whose
 * `inputs` do not load would guard nothing, so it proves nothing. A bad
 * `ci.proof.ignore` is a warning and ignores nothing.
 */
async function configAt(
  root: AbsolutePath,
  commit: string,
): Promise<ProofConfig | { readonly invalid: string }> {
  const listed = await git(root, ["ls-tree", "-z", "--name-only", commit, "--", CONFIG_FILE]);
  if (listed.code !== 0) return { invalid: failureOf(listed, GIT_TIMEOUT_MS) };
  if (listed.stdout.length === 0) {
    return { inputs: [], ignore: [], sharedRef: DEFAULT_SHARED_REF, warnings: [] };
  }
  const blob = await git(root, ["cat-file", "blob", `${commit}:${CONFIG_FILE}`]);
  if (blob.code !== 0) return { invalid: failureOf(blob, GIT_TIMEOUT_MS) };
  let parsed: unknown;
  try {
    parsed = JSON.parse(blob.stdout.toString("utf8"));
  } catch (error) {
    return { invalid: `${CONFIG_FILE} is not valid JSON (${(error as Error).message})` };
  }
  if (!isRecord(parsed)) return { invalid: `${CONFIG_FILE} is not a JSON object` };
  const inputs = inputsOf(parsed.inputs);
  if (typeof inputs === "string") return { invalid: `"inputs" ${inputs}` };
  const warnings: string[] = [];
  const ignore = ignoreOf(parsed);
  if (typeof ignore === "string")
    warnings.push(`"ci.proof.ignore" at ${commit.slice(0, 8)} ${ignore}; nothing ignored from it`);
  const shared = isRecord(parsed.shared) ? parsed.shared.ref : undefined;
  const sharedRef = typeof shared === "string" && shared !== "" ? shared : DEFAULT_SHARED_REF;
  return { inputs, ignore: typeof ignore === "string" ? [] : ignore, sharedRef, warnings };
}

function isStrings(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}

function inputsOf(value: unknown): PolicyInputs | string {
  if (value === undefined) return [];
  const lists = isStrings(value)
    ? [value]
    : isRecord(value) && Object.values(value).every(isStrings)
      ? (Object.values(value) as string[][])
      : null;
  if (lists === null) return "is neither a list of globs nor a map of them";
  for (const list of lists) {
    const problem = compilesInputGlobs(list);
    if (problem !== null) return problem;
  }
  if (!Array.isArray(value)) {
    for (const test of Object.keys(value as object)) {
      try {
        globToRegExp(test);
      } catch (error) {
        return `has a test-file glob Squeal cannot use: ${(error as Error).message}`;
      }
    }
  }
  return value as PolicyInputs;
}

function ignoreOf(config: Record<string, unknown>): readonly string[] | string {
  const ci = config.ci;
  const proof = isRecord(ci) ? ci.proof : undefined;
  const ignore = isRecord(proof) ? proof.ignore : undefined;
  if (ignore === undefined) return [];
  if (!isStrings(ignore)) return "is not a list of globs";
  const problem = compilesInputGlobs(ignore);
  return problem === null ? ignore : problem;
}

/** The paths that differ between two commits' trees, renames as a delete and an add. */
async function treeDiff(
  root: AbsolutePath,
  against: string,
  head: string,
): Promise<RelativePath[] | string> {
  const args = ["diff-tree", "-r", "--no-renames", "--name-only", "-z", against, head];
  const diff = await git(root, args);
  if (diff.code !== 0) return failureOf(diff, GIT_TIMEOUT_MS);
  return diff.stdout
    .toString("utf8")
    .split("\0")
    .filter((path) => path !== "");
}

/** An export read: the bundle, whether it is a carry export, and where it came from. */
interface LoadedExport {
  readonly bundle: ResultsBundle;
  readonly from: string;
}

/** Spec 018 D40, D41: any `carry` but absent or `false` is a carry export. */
function isCarry(bundle: ResultsBundle): boolean {
  const carry = (bundle.header as { carry?: unknown }).carry;
  return carry !== undefined && carry !== false;
}

/** The export in the results commit `ref` names, or why not. */
async function exportOfRef(root: AbsolutePath, ref: string): Promise<ResultsBundle | string> {
  const blob = await git(root, ["cat-file", "blob", `${ref}:${EXPORT_NAME}`]);
  if (blob.code !== 0) return `${ref} holds no ${EXPORT_NAME}`;
  const bundle = decodeBundle(blob.stdout);
  if (typeof bundle === "string") return `${ref}: ${bundle}`;
  // D14: a results ref named by a commit holds that commit's export.
  const named = ref.split("/").at(-1) ?? "";
  if (isSha(named) && bundle.header.commit !== named) {
    return `${ref} holds the export of ${String(bundle.header.commit).slice(0, 8)}, not of ${named.slice(0, 8)}`;
  }
  return bundle;
}

/** `--export`: a file when one is at the path, else a ref of this clone. */
async function loadExport(
  root: AbsolutePath,
  cwd: string,
  spec: string,
): Promise<LoadedExport | string> {
  const file = resolve(cwd, spec);
  let isFile = false;
  try {
    isFile = statSync(file).isFile();
  } catch {}
  if (isFile) {
    let bytes: Buffer;
    try {
      bytes = readFileSync(file);
    } catch (error) {
      return `cannot read ${spec}: ${(error as Error).message}`;
    }
    const bundle = decodeBundle(bytes);
    return typeof bundle === "string" ? `${spec}: ${bundle}` : { bundle, from: spec };
  }
  if (spec.startsWith("-") || (await commitOf(root, spec)) === null) {
    return `${spec} is neither a file nor a ref here`;
  }
  const bundle = await exportOfRef(root, spec);
  return typeof bundle === "string" ? bundle : { bundle, from: spec };
}

/** D41: the proof of `options.head` against each `options.against` commit, in order. */
export async function prove(options: ProofOptions): Promise<ProofReport> {
  const { root } = options;
  const warnings: string[] = [];
  const head = await commitOf(root, options.head);
  if (head === null) {
    warnings.push(`--head ${options.head} is not a commit here; nothing proven`);
    return verdict(null, [], warnings);
  }
  const headConfig = await configAt(root, head);
  if ("invalid" in headConfig) {
    warnings.push(`${CONFIG_FILE} at --head cannot guard (${headConfig.invalid}); nothing proven`);
    return verdict(head, [], warnings);
  }
  warnings.push(...headConfig.warnings);
  const ignored = ignoreMatcher([options.configIgnore ? headConfig.ignore : [], options.ignore]);
  const given: ResultsBundle[] = [];
  const carried = new Set<string>();
  for (const spec of options.exports) {
    const loaded = await loadExport(root, options.cwd, spec);
    if (typeof loaded === "string") warnings.push(`--export ${loaded}; not used`);
    else if (isCarry(loaded.bundle)) {
      warnings.push(`--export ${loaded.from} is a carry export, not full-suite evidence; refused`);
      if (loaded.bundle.header.commit !== null) carried.add(loaded.bundle.header.commit);
    } else given.push(loaded.bundle);
  }
  const candidates: Candidate[] = [];
  for (const against of options.against) {
    candidates.push(await candidate(root, against, head, headConfig, ignored, given, carried));
  }
  return verdict(head, candidates, warnings);
}

async function candidate(
  root: AbsolutePath,
  against: string,
  head: string,
  headConfig: ProofConfig,
  ignored: (path: RelativePath) => boolean,
  given: readonly ResultsBundle[],
  carried: ReadonlySet<string>,
): Promise<Candidate> {
  const commit = await commitOf(root, against);
  if (commit === null) return { against, status: "unavailable", reason: "not a commit here" };
  if (carried.has(commit)) {
    return { against, status: "refused", reason: "its export is a carry export" };
  }
  const config = await configAt(root, commit);
  if ("invalid" in config) {
    return {
      against,
      status: "refused",
      reason: `${CONFIG_FILE} cannot guard (${config.invalid})`,
    };
  }
  const own = await exportOfRef(root, refOf(headConfig.sharedRef, commit));
  const bundles = [...given];
  if (typeof own !== "string") {
    if (isCarry(own)) {
      return { against, status: "refused", reason: "its export is a carry export" };
    }
    bundles.push(own);
  }
  const diff = await treeDiff(root, commit, head);
  if (typeof diff === "string") return { against, status: "unavailable", reason: diff };
  const exported = bundles.length === 0 ? null : exportGuard(bundles);
  const guarded = guardMatcher({ inputs: [headConfig.inputs, config.inputs], exported });
  return {
    against,
    status: "compared",
    commit,
    judged: judge(diff, ignored, guarded),
    guardCoverage: exported === null ? "inputs-only" : "inputs+export",
  };
}
