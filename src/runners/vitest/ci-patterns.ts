import { isAbsolute, posix, relative, sep } from "node:path";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import {
  compileTestPatterns,
  discoveryWithoutAbsolute,
  vitestExcludes,
  withoutAbsoluteOperands,
} from "../../core/keys/test-patterns.js";
import type { ExportedTestPatterns } from "../../core/store/transfer-bundle.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";

/*
 * Spec 018 D36 (row 018-89): what `vitest-ci.cjs` recorded of a project's
 * test-file globs and of the root's `projects`, as a part holds them:
 * relative to the repository, never an absolute path (D2).
 *
 * Vitest lists a project's test files from `dir`, else `root`, with
 * tinyglobby and `dot: true` (`globProjectFiles`): `include` and
 * `includeSource` minus `exclude`, and with `typecheck.enabled` also
 * `typecheck.include` minus `typecheck.exclude` (without the first when
 * `typecheck.only`). `includeSource` files count as test files only when
 * they contain `import.meta.vitest`; the patterns take them all, which may
 * name more test files than Vitest lists, never fewer. One `exclude` stands
 * for both lists, so a typecheck `exclude` that differs is unsupported.
 */

/** The globs as the hook writes them; `null` when they did not read. */
export interface RawPatterns {
  readonly root: AbsolutePath;
  readonly dir: AbsolutePath | null;
  readonly include: readonly string[];
  readonly exclude: readonly string[];
  readonly includeSource: readonly string[];
  readonly typecheck: {
    readonly enabled: boolean;
    readonly only: boolean;
    readonly include: readonly string[];
    readonly exclude: readonly string[];
  };
}

/** The root config's `projects` paths and globs and their root; `projects: null` without any. */
export interface RawDiscovery {
  readonly root: AbsolutePath;
  readonly projects: readonly string[] | null;
}

/**
 * The project's patterns, or `undefined` when the hook recorded none or its
 * directory is outside the repository. A glob with an absolute operand
 * (itself, a brace alternative, after `!`) is left out and marks the
 * patterns unsupported.
 */
export function vitestTestPatterns(
  raw: RawPatterns | null | undefined,
  paths: WorktreePaths,
): ExportedTestPatterns | undefined {
  if (raw === null || raw === undefined) return undefined;
  const dir = raw.dir ?? raw.root;
  const cwd = dir === paths.root ? "" : paths.toRelative(dir);
  if (cwd === null) return undefined;
  const { typecheck } = raw;
  const tests = typecheck.enabled && typecheck.only ? [] : [...raw.include, ...raw.includeSource];
  const include = [...tests, ...(typecheck.enabled ? typecheck.include : [])];
  const differs = typecheck.enabled && !sameSet(typecheck.exclude, raw.exclude);
  // D2 (review 0.1.786 B2): a glob with an absolute operand anywhere is left out, never written.
  const patterns = withoutAbsoluteOperands({
    ...(cwd === "" ? {} : { cwd }),
    include: [...new Set(include)],
    exclude: [...new Set(vitestExcludes(raw.exclude))],
    dot: true,
  });
  if (patterns === undefined) return undefined;
  const unsupported = differs || typeof compileTestPatterns(patterns) !== "function";
  return unsupported ? { ...patterns, unsupported: true } : patterns;
}

/**
 * The root's `projects` as repository-relative globs, sorted; `[]` when it
 * declares none; `undefined` when one cannot be written relative to the
 * repository or holds an absolute operand.
 */
export function vitestDiscovery(
  raw: RawDiscovery | null | undefined,
  paths: WorktreePaths,
): readonly string[] | undefined {
  if (raw === null || raw === undefined) return undefined;
  if (raw.projects === null) return [];
  const base = raw.root === paths.root ? "" : paths.toRelative(raw.root);
  if (base === null) return undefined;
  const out: string[] = [];
  for (const definition of raw.projects) {
    const negated = definition.startsWith("!");
    const glob = negated ? definition.slice(1) : definition;
    const from = fromRoot(glob, base, paths);
    if (from === null) return undefined;
    out.push(`${negated ? "!" : ""}${from}`);
  }
  // D2 (review 0.1.786 B2): an absolute operand inside a glob leaves the list out.
  return discoveryWithoutAbsolute([...new Set(out)].sort(compare));
}

/** `glob`, relative to the Vitest root `base`, as relative to the repository; `null` outside it. */
function fromRoot(glob: string, base: RelativePath | "", paths: WorktreePaths): string | null {
  if (isAbsolute(glob)) {
    const inside = relative(paths.root, glob).split(sep).join("/");
    return inside === "" || inside === ".." || inside.startsWith("../") || isAbsolute(inside)
      ? null
      : inside;
  }
  const joined = posix.normalize(posix.join(base, glob));
  if (joined === ".." || joined.startsWith("../")) return null;
  return joined === "./" ? "." : joined;
}

function sameSet(a: readonly string[], b: readonly string[]): boolean {
  const left = new Set(a);
  const right = new Set(b);
  return left.size === right.size && [...left].every((item) => right.has(item));
}
