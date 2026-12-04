import { execFile } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join, posix, relative, sep } from "node:path";
import { loadPolicy } from "../../core/daemon/policy.js";
import { runGit, splitNul } from "../../core/fs/git.js";
import { worktreeIdFor } from "../../core/fs/git-layout.js";
import { isRecord } from "../../core/fs/json.js";
import { createInputMatcher, globToRegExp } from "../../core/keys/glob.js";
import { withStatusStore } from "../../core/status/open.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { Policy } from "../../core/types/policy.js";
import { verdictOf } from "../../core/verdict/decide.js";
import { readCounted } from "../../core/verdict/reads.js";

/*
 * Read-only facts of one worktree for `squeal setup --plan` (spec 005 D3
 * step 2): its tracked files, its manifests and its test files. Nothing here
 * writes. Configs are read as text; the one exception is the project's own
 * `vitest list`, run when no daemon has listed the test files yet (D3 as
 * amended 2026-12-04, row 005-145).
 */

/** A `package.json`, by its directory relative to the root (`""` for the root). */
export interface Manifest {
  readonly dir: string;
  readonly value: Record<string, unknown>;
}

/** What the plan reads once and every part shares. */
export interface RepoFacts {
  readonly root: AbsolutePath;
  /** `git ls-files`, worktree-relative. */
  readonly tracked: readonly string[];
  readonly manifests: readonly Manifest[];
  readonly testFiles: TestFiles;
}

/**
 * The worktree's test files. `store` when a daemon listed them (both
 * runners); else `vitest` when the project's own Vitest listed them
 * (`vitest list --filesOnly --json`, row 005-145); else `config-text` from
 * the `include` and `exclude` string arrays of a Vitest config read as text,
 * or `default` from Vitest's own defaults, over the tracked files.
 */
export interface TestFiles {
  readonly source: "store" | "vitest" | "config-text" | "default";
  readonly paths: readonly string[];
  /** With `source` `vitest`: the Vitest project names it listed files of, sorted; absent otherwise. */
  readonly projects?: readonly string[];
  /**
   * With `source` `store` or `vitest`: each project and test file listed,
   * once, sorted (row 005-149). A store row's project names its runner (a
   * `nodeTest`, `pytest` or `jest` entry's name, else Vitest); a Vitest
   * listing's are all Vitest's. Absent when nothing listed them.
   */
  readonly entries?: readonly TestFileEntry[];
  /** Of `runs`, those with a current result; `null` when no daemon listed them. */
  readonly current: number | null;
  /**
   * One per project and test file as the daemon runs them (row 005-80): the
   * store's rows, or Vitest's listing (row 005-149); `null` when neither listed them.
   */
  readonly runs: number | null;
}

/** One project and test file, as a runner lists and the daemon runs it. */
export interface TestFileEntry {
  readonly project: string;
  readonly path: string;
}

export async function readRepoFacts(root: AbsolutePath): Promise<RepoFacts> {
  const tracked = splitNul(await runGit(root, ["ls-files", "-z"]));
  const manifests: Manifest[] = [];
  for (const path of tracked) {
    if (posix.basename(path) !== "package.json" || path.split("/").includes("node_modules"))
      continue;
    const value = readJson(join(root, path));
    if (isRecord(value)) manifests.push({ dir: posix.dirname(path).replace(/^\.$/, ""), value });
  }
  return { root, tracked, manifests, testFiles: await listTestFiles(root, tracked) };
}

/** The parsed JSON at `path`, or `null` when it is missing or not JSON. */
export function readJson(path: string): unknown {
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return null;
  }
}

/** The text at `path`, or `null` when it cannot be read. */
export function readText(path: string): string | null {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
}

/** The manifest whose directory is nearest above `dir`, the root's when none is. */
export function nearestManifest(facts: RepoFacts, dir: string): Manifest {
  for (let d = dir; ; d = posix.dirname(d)) {
    const key = d === "." ? "" : d;
    const found = facts.manifests.find((m) => m.dir === key);
    if (found !== undefined) return found;
    if (key === "") return { dir: "", value: {} };
  }
}

/** The manifest's `scripts` that are strings. */
export function scriptsOf(manifest: Manifest): [string, string][] {
  const scripts = manifest.value.scripts;
  if (!isRecord(scripts)) return [];
  return Object.entries(scripts).filter((entry): entry is [string, string] => {
    return typeof entry[1] === "string";
  });
}

/** Whether git tracks `path` (worktree-relative). */
export function isTracked(facts: RepoFacts, path: string): boolean {
  return facts.tracked.includes(path);
}

/** The worktree root of every other worktree git lists, the main checkout first. */
export async function otherWorktrees(root: AbsolutePath): Promise<string[]> {
  const out = await runGit(root, ["worktree", "list", "--porcelain", "-z"]).catch(() => "");
  return splitNul(out)
    .filter((field) => field.startsWith("worktree "))
    .map((field) => field.slice("worktree ".length))
    .filter((path) => path !== root);
}

/** Of `paths` (worktree-relative directories), those git ignores. */
export async function ignoredDirs(root: AbsolutePath, paths: readonly string[]): Promise<string[]> {
  if (paths.length === 0) return [];
  const out = await runGit(root, ["check-ignore", "--no-index", "--stdin", "-z"], {
    input: paths.map((p) => `${p}/\0`).join(""),
    okCodes: [0, 1],
  });
  return splitNul(out).map((p) => p.replace(/\/$/, ""));
}

/** Gitignored directories that exist, `node_modules` and `.git` left out. */
export async function existingIgnoredDirs(root: AbsolutePath): Promise<string[]> {
  const out = await runGit(root, [
    "ls-files",
    "--others",
    "--ignored",
    "--exclude-standard",
    "--directory",
    "-z",
  ]);
  return splitNul(out)
    .filter((p) => p.endsWith("/"))
    .map((p) => p.replace(/\/$/, ""))
    .filter((p) => !/(^|\/)(node_modules|\.git)(\/|$)/.test(p));
}

const VITEST_CONFIGS = ["vitest.config", "vite.config"].flatMap((base) =>
  ["ts", "mts", "cts", "js", "mjs", "cjs"].map((ext) => `${base}.${ext}`),
);
/** Vitest's defaults (vitest.dev/config/include, /exclude), the part that names paths. */
const DEFAULT_INCLUDE = ["**/*.{test,spec}.?(c|m)[jt]s?(x)"];
const DEFAULT_EXCLUDE = ["**/node_modules/**", "**/dist/**"];

async function listTestFiles(root: AbsolutePath, tracked: readonly string[]): Promise<TestFiles> {
  const listed = withStatusStore(root, {}, ({ store }) => {
    const id = worktreeIdFor(root);
    const rows = store.testFileKeys.list(id);
    if (rows.length === 0) return null;
    // Row 005-80: both counts are per project and file; `paths` is not (it printed `-55`).
    const verdict = verdictOf(readCounted(store, id)).counts;
    const paths = [...new Set(rows.map((row) => row.testFile.path))].sort();
    const entries = distinctEntries(
      rows.map(({ testFile: { project, path } }) => ({ project, path })),
    );
    return { paths, entries, current: verdict.byClass.current, runs: verdict.testFiles };
  });
  if (listed !== null && "paths" in listed) {
    return { source: "store", ...listed };
  }
  const { policy } = loadPolicy(root);
  const fromVitest = await vitestListing(root, policy);
  if (fromVitest !== null) return fromVitest;
  const config = VITEST_CONFIGS.map((name) => readText(join(root, name))).find((t) => t !== null);
  const include = config == null ? [] : stringArrays(config, "include");
  const exclude = config == null ? [] : stringArrays(config, "exclude");
  const included = matcher(include.length > 0 ? include : DEFAULT_INCLUDE);
  const excluded = matcher([...exclude, ...DEFAULT_EXCLUDE]);
  // Policy `vitest.exclude` drops files as the adapter does (task 004-81); the store's rows
  // already lack them.
  const notCovered = createInputMatcher(policy.vitest.exclude);
  return {
    source: include.length > 0 ? "config-text" : "default",
    paths: tracked.filter((path) => included(path) && !excluded(path) && !notCovered(path)),
    current: null,
    runs: null,
  };
}

/** How long `vitest list` may take before the plan reads the config as text instead. */
export const VITEST_LIST_TIMEOUT_MS = 15_000;

/**
 * The test files the project's own Vitest lists (D3 as amended 2026-12-04,
 * row 005-145), as the adapter would run them: policy `vitest.excludeProjects`
 * and `vitest.exclude` applied. `null`, so the plan reads the config as text,
 * when no Vitest is installed or the listing fails, times out or is not JSON.
 */
async function vitestListing(root: AbsolutePath, policy: Policy): Promise<TestFiles | null> {
  const bin = vitestBin(root);
  if (bin === null) return null;
  const out = await new Promise<string | null>((resolve) => {
    execFile(
      bin,
      ["list", "--filesOnly", "--json"],
      {
        cwd: root,
        timeout: VITEST_LIST_TIMEOUT_MS,
        maxBuffer: 64 * 1024 * 1024,
        env: listEnv(),
      },
      (error, stdout) => resolve(error === null ? stdout : null),
    ).stdin?.end();
  });
  const entries = out === null ? null : listedEntries(out);
  if (entries === null) return null;
  const roots = [root, realPath(root)];
  const excludedProject = (name: string) =>
    policy.vitest.excludeProjects.some((pattern) => projectMatches(pattern, name));
  const notCovered = createInputMatcher(policy.vitest.exclude);
  const included: TestFileEntry[] = [];
  for (const { file, projectName } of entries) {
    if (projectName !== "" && excludedProject(projectName)) continue;
    const path = insideRoot(roots, file);
    if (path === null || notCovered(path)) continue;
    included.push({ project: projectName, path });
  }
  const listed = distinctEntries(included);
  const projects = new Set(listed.map((e) => e.project).filter((name) => name !== ""));
  // A listing proves what would run, never that a result is current: `current` stays `null`.
  return {
    source: "vitest",
    paths: [...new Set(listed.map((e) => e.path))].sort(),
    projects: [...projects].sort(),
    entries: listed,
    current: null,
    runs: listed.length,
  };
}

/** `entries` once each, sorted by path, then project. */
function distinctEntries(entries: readonly TestFileEntry[]): TestFileEntry[] {
  const byKey = new Map(entries.map((e) => [`${e.path}\0${e.project}`, e]));
  return [...byKey.values()].sort(
    (a, b) => compare(a.path, b.path) || compare(a.project, b.project),
  );
}

const compare = (a: string, b: string): number => (a < b ? -1 : a > b ? 1 : 0);

/** The environment without a calling Vitest's own variables (a test runs the plan), colour off. */
function listEnv(): NodeJS.ProcessEnv {
  const env: NodeJS.ProcessEnv = { NO_COLOR: "1", FORCE_COLOR: "0" };
  for (const [name, value] of Object.entries(process.env)) {
    if (!name.startsWith("VITEST") && !(name in env)) env[name] = value;
  }
  return env;
}

/** `node_modules/.bin/vitest` from the root up, as Node looks for a package; `null` when none is. */
function vitestBin(root: string): string | null {
  for (let dir = root; ; dir = dirname(dir)) {
    const bin = join(dir, "node_modules", ".bin", "vitest");
    if (existsSync(bin)) return bin;
    if (dirname(dir) === dir) return null;
  }
}

/**
 * `vitest list --json`'s `{ file, projectName? }[]`, or `null` when `text` is
 * not that; a line a config printed before the array is skipped.
 */
function listedEntries(text: string): { file: string; projectName: string }[] | null {
  const start = text.search(/^\[/m);
  if (start < 0) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(text.slice(start));
  } catch {
    return null;
  }
  if (!Array.isArray(parsed)) return null;
  const entries: { file: string; projectName: string }[] = [];
  for (const entry of parsed) {
    if (!isRecord(entry) || typeof entry.file !== "string") return null;
    const name = typeof entry.projectName === "string" ? entry.projectName : "";
    entries.push({ file: entry.file, projectName: name });
  }
  return entries;
}

/** `file` (absolute) as a worktree-relative POSIX path, or `null` when it lies outside every root. */
function insideRoot(roots: readonly string[], file: string): string | null {
  for (const root of roots) {
    const path = relative(root, file);
    if (path !== "" && !path.startsWith("..") && !path.startsWith(sep) && !/^[A-Za-z]:/.test(path))
      return path.split(sep).join("/");
  }
  return null;
}

function realPath(path: string): string {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
}

/**
 * Whether a `vitest.excludeProjects` entry names `name`: Vitest 5's
 * `wildcardPatternToRegExp`, as `src/runners/vitest/exclude.ts` matches it
 * (`*` a wildcard, case aside). Kept here: setup imports no runner folder.
 */
function projectMatches(pattern: string, name: string): boolean {
  const escaped = pattern.split("*").map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  return new RegExp(`^${escaped.join(".*")}$`, "i").test(name);
}

/** Every string literal of every `<key>: [...]` array in `text`. */
function stringArrays(text: string, key: string): string[] {
  const out: string[] = [];
  for (const match of text.matchAll(new RegExp(`\\b${key}\\s*:\\s*\\[([^\\]]*)\\]`, "g"))) {
    for (const literal of (match[1] as string).matchAll(/(["'`])([^"'`]*)\1/g)) {
      out.push(literal[2] as string);
    }
  }
  return out;
}

/** Globs as Vitest reads them, `?(x)` extglobs widened to `{,x}`. */
function matcher(globs: readonly string[]): (path: string) => boolean {
  const patterns = globs.flatMap((glob) => {
    try {
      const widened = glob.replace(
        /\?\(([^)]*)\)/g,
        (_, x: string) => `{,${x.replaceAll("|", ",")}}`,
      );
      return [globToRegExp(widened)];
    } catch {
      return [];
    }
  });
  return (path) => patterns.some((pattern) => pattern.test(path));
}

/** True when `dir` exists under the root. */
export function dirExists(root: AbsolutePath, dir: string): boolean {
  return existsSync(join(root, dir));
}
