import { runGit, splitNul } from "../fs/git.js";
import { createInputMatcher } from "../keys/glob.js";
import { CODE_EXTENSIONS } from "../types/code.js";
import type { AbsolutePath, RelativePath } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import { touchesInstall } from "./install.js";

/*
 * Spec 026 D14.4 (row 026-44): whether a path a dormant remote sees change
 * is test-relevant, decided with no runner host. Test-relevant: a listed
 * test file or a path of this worktree's closure index; a path of any
 * closure the clone's store holds (all branches; read here only to decide a
 * wake, never as a listing, a key or a result); a declared `inputs` path; an
 * install file; a runner config file; and, while this worktree has no
 * closure index, any code file or one a node:test or pytest `include` glob
 * names. Anything else, such as `docs/foo.md` outside every stored closure,
 * leaves the remote dormant. The rule errs toward waking.
 */

/** What the wake hint reads; each is read only when the paths before it did not decide. */
export interface WakeHintSources {
  readonly policy: Policy;
  /** The paths of this worktree's listed test files. */
  readonly listed: ReadonlySet<RelativePath>;
  /** Whether this worktree's closure index holds `path` (`keys.index.reverse`). */
  readonly inClosureIndex: (path: RelativePath) => boolean;
  /** Whether this worktree has a closure index at all: a stored listing of its own. */
  readonly hasClosureIndex: boolean;
  /** Every path of every closure the clone's store holds (`store.testFiles`). */
  readonly storedClosurePaths: () => ReadonlySet<RelativePath>;
}

/**
 * Runner and policy config files: a change to one may change which files
 * are tests or what they read. Squeal's own config is one too.
 */
const RUNNER_CONFIG =
  /(?:^|\/)(?:(?:vitest|vite|jest)\.(?:config|workspace)(?:\.[\w-]+)*\.[cm]?[jt]sx?|vitest\.workspace\.json|jest\.config\.json|pytest\.ini|pyproject\.toml|setup\.cfg|tox\.ini|conftest\.py|tsconfig[\w.-]*\.json|squeal\.config\.json)$/;

/** Project lockfiles: an install follows a change to one, which may change every key. */
const LOCKFILE =
  /(?:^|\/)(?:package-lock\.json|npm-shrinkwrap\.json|pnpm-lock\.yaml|yarn\.lock|bun\.lockb?|poetry\.lock|uv\.lock|Pipfile\.lock|requirements[\w.-]*\.txt)$/;

/** D14.4: whether `path` is a runner config file. */
export function isRunnerConfigPath(path: RelativePath): boolean {
  return RUNNER_CONFIG.test(path);
}

/** D14.4: whether any of `paths` is test-relevant. */
export function anyTestRelevant(paths: readonly RelativePath[], sources: WakeHintSources): boolean {
  if (paths.length === 0) return false;
  const quick = paths.some(
    (path) =>
      sources.listed.has(path) ||
      sources.inClosureIndex(path) ||
      touchesInstall(path) ||
      LOCKFILE.test(path) ||
      isRunnerConfigPath(path),
  );
  if (quick) return true;
  const inputs = declaredInputs(sources.policy);
  if (paths.some(inputs)) return true;
  if (!sources.hasClosureIndex) {
    const included = includedTests(sources.policy);
    if (paths.some((path) => isCodePath(path) || included(path))) return true;
  }
  const stored = sources.storedClosurePaths();
  return paths.some((path) => stored.has(path));
}

/**
 * D14.3: the paths dirty against `HEAD`, untracked ones included, as `git
 * status` lists them: a new worktree's scan seeds every path, so the scan's
 * changes cannot tell what changed. A failed read lists `null`: the caller
 * wakes, erring toward waking.
 */
export async function dirtyPaths(root: AbsolutePath): Promise<RelativePath[] | null> {
  try {
    const status = await runGit(root, [
      "status",
      "--porcelain=v1",
      "-z",
      "--untracked-files=all",
      "--ignore-submodules=all",
      "--no-renames",
    ]);
    return splitNul(status).map((line) => line.slice(3) as RelativePath);
  } catch {
    return null;
  }
}

/** Whether `path` has an extension the complexity counter reads (`CODE_EXTENSIONS`). */
function isCodePath(path: RelativePath): boolean {
  const dot = path.lastIndexOf(".");
  return dot > path.lastIndexOf("/") && Object.hasOwn(CODE_EXTENSIONS, path.slice(dot));
}

/** The `inputs` globs, of the list form and of every map entry. */
function declaredInputs(policy: Policy): (path: RelativePath) => boolean {
  const { inputs } = policy;
  const globs = Array.isArray(inputs) ? inputs : Object.values(inputs).flat();
  return safeMatcher(globs as readonly string[]);
}

/** The node:test and pytest `include` globs, each under its entry's `cwd`. */
function includedTests(policy: Policy): (path: RelativePath) => boolean {
  const globs = [...policy.nodeTest, ...policy.pytest].flatMap((entry) =>
    entry.include.map((glob) => under(entry.cwd, glob)),
  );
  return safeMatcher(globs);
}

function under(cwd: string | undefined, glob: string): string {
  const base = (cwd ?? "").replace(/^\.\/?/, "").replace(/\/+$/, "");
  const rest = glob.replace(/^\.\//, "");
  return base === "" ? rest : `${base}/${rest}`;
}

/** A matcher of `globs`; a glob the compiler refuses matches every path, so the hint wakes. */
function safeMatcher(globs: readonly string[]): (path: RelativePath) => boolean {
  try {
    return createInputMatcher(globs);
  } catch {
    return () => true;
  }
}
