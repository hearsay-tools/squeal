import { runGit, splitNul } from "../fs/git.js";
import { declaredInputMatcher } from "../keys/closure.js";
import { createInputMatcher } from "../keys/glob.js";
import { worktreeEnvironments } from "../store/environments.js";
import { CODE_EXTENSIONS } from "../types/code.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import { listedKinds, projectsOf } from "../types/runner-kinds.js";
import type { Store } from "../types/store.js";
import { touchesInstall } from "./install.js";

/*
 * Spec 026 D14.4 (row 026-44): whether a path a dormant remote sees change
 * is test-relevant, decided with no runner host. Test-relevant: a listed
 * test file or a path of this worktree's closure index; a path of any
 * closure the clone's store holds (all branches; read here only to decide a
 * wake, never as a listing, a key or a result); a declared `inputs` path; an
 * install file; a runner config file; a setup or environment file the keys
 * read; and any code file or one a node:test or pytest `include` glob names,
 * while this worktree has no closure index, or once it has one, when the
 * revision added the path (row 026-62: a new file is in no closure yet).
 * Anything else, such as `docs/foo.md` outside every stored closure,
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
  /**
   * Row 026-62: whether `path` is a setup or environment file the keys read
   * (`keys.isEnvironmentInput`, or the worktree's stored environments).
   */
  readonly isEnvironmentInput: (path: RelativePath) => boolean;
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

/**
 * D14.4: whether any of `paths` is test-relevant. `added`, a subset of
 * `paths`, are the ones with no earlier content (a new file; at start, an untracked or
 * added one): the code and include test holds for them whatever the closure
 * index says (row 026-62).
 */
export function anyTestRelevant(
  paths: readonly RelativePath[],
  sources: WakeHintSources,
  added: readonly RelativePath[] = [],
): boolean {
  if (paths.length === 0) return false;
  const quick = paths.some(
    (path) =>
      sources.listed.has(path) ||
      sources.inClosureIndex(path) ||
      touchesInstall(path) ||
      LOCKFILE.test(path) ||
      isRunnerConfigPath(path) ||
      sources.isEnvironmentInput(path),
  );
  if (quick) return true;
  const inputs = declaredInputs(sources.policy);
  if (paths.some(inputs)) return true;
  const unclosed = sources.hasClosureIndex ? added : paths;
  if (unclosed.length > 0) {
    const included = includedTests(sources.policy);
    if (unclosed.some((path) => isCodePath(path) || included(path))) return true;
  }
  const stored = sources.storedClosurePaths();
  return paths.some((path) => stored.has(path));
}

/** D14.3: the paths dirty against `HEAD`; `added` are those `HEAD` lacks (row 026-62). */
export interface DirtyPaths {
  readonly paths: readonly RelativePath[];
  readonly added: readonly RelativePath[];
}

/**
 * D14.3: the paths dirty against `HEAD`, untracked ones included, as `git
 * status` lists them: a new worktree's scan seeds every path, so the scan's
 * changes cannot tell what changed. An untracked path, or one added to the
 * index (`A` on either side), is added. A failed read is `null`: the caller
 * wakes, erring toward waking.
 */
export async function dirtyPaths(root: AbsolutePath): Promise<DirtyPaths | null> {
  try {
    const status = await runGit(root, [
      "status",
      "--porcelain=v1",
      "-z",
      "--untracked-files=all",
      "--ignore-submodules=all",
      "--no-renames",
    ]);
    const paths: RelativePath[] = [];
    const added: RelativePath[] = [];
    for (const line of splitNul(status)) {
      const path = line.slice(3) as RelativePath;
      paths.push(path);
      const xy = line.slice(0, 2);
      if (xy === "??" || xy.includes("A")) added.push(path);
    }
    return { paths, added };
  } catch {
    return null;
  }
}

/**
 * Row 026-62: the config and setup files of the environments `worktreeId`
 * keyed with last, as stored. A dormant daemon has read no environment, so
 * `keys.isEnvironmentInput` knows none of them yet.
 */
export function storedEnvironmentFiles(store: Store, worktreeId: WorktreeId): Set<RelativePath> {
  const files = new Set<RelativePath>();
  for (const { descriptor } of worktreeEnvironments(store, worktreeId)) {
    for (const [path] of descriptor?.files ?? []) files.add(path);
  }
  return files;
}

/** Whether `path` has an extension the complexity counter reads (`CODE_EXTENSIONS`). */
function isCodePath(path: RelativePath): boolean {
  const dot = path.lastIndexOf(".");
  return dot > path.lastIndexOf("/") && Object.hasOwn(CODE_EXTENSIONS, path.slice(dot));
}

/**
 * The `inputs` globs, of the list form and of every map entry, each rule
 * matched on its own (spec 018 D35); a rule the compiler refuses wakes.
 */
function declaredInputs(policy: Policy): (path: RelativePath) => boolean {
  try {
    return declaredInputMatcher(policy.inputs);
  } catch {
    return () => true;
  }
}

/** The node:test and pytest `include` globs, each under its entry's `cwd`. */
function includedTests(policy: Policy): (path: RelativePath) => boolean {
  const globs: string[] = [];
  for (const kind of listedKinds(policy)) {
    // Jest left out: row 011-452
    if (kind === "jest") continue;
    for (const entry of projectsOf(policy, kind)) {
      for (const glob of entry.include) globs.push(under(entry.cwd, glob));
    }
  }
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
