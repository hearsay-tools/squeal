import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { ciCommand } from "../../src/cli/ci.js";
import type { CliIo } from "../../src/cli/main.js";
import type { SelectPlan } from "../../src/core/ci/select-types.js";
import type { EnvironmentDescriptor } from "../../src/core/keys/environment-descriptor.js";
import type {
  ExportedEnvironment,
  ExportedResult,
  ExportedTestFile,
  ExportedTestPatterns,
  ObservedEntries,
  ResultsBundle,
} from "../../src/core/store/transfer-bundle.js";
import type { CheckKey, EnvironmentHash } from "../../src/core/types/keys.js";
import { JEST_ADAPTER_VERSION } from "../../src/runners/jest/version.js";
import { NODE_TEST_ADAPTER_VERSION } from "../../src/runners/node-test/version.js";
import { PYTEST_ADAPTER_VERSION } from "../../src/runners/pytest/version.js";
import { VITEST_ADAPTER_VERSION } from "../../src/runners/vitest/version.js";
import { exportOf, git } from "../shared/remote.js";

/*
 * Spec 018 D37, D38 (row 018-91): a scratch repository for `ci select`, with
 * a bare `origin`, a `main` whose commits get hand-built exports (published
 * as `refs/squeal/<sha>` locally or on the remote), and a branch to select
 * for. No `node_modules`, no daemon, no store.
 */

export interface SelectRepo {
  readonly dir: string;
  readonly root: string;
  readonly remote: string;
  /** Writes `files` (a `null` text deletes) and commits on the current branch; the commit. */
  commit(files: Readonly<Record<string, string | null>>): string;
  /** Pushes `main` to `origin`, and sets `origin/HEAD`. */
  pushMain(): void;
  /** A results ref of `commit`: on the remote by default, else only here. */
  publish(commit: string, bundle: Partial<ResultsBundle>, where?: "remote" | "local"): void;
  /** An export file in the scratch directory; its path. */
  exportFile(name: string, commit: string, bundle: Partial<ResultsBundle>): string;
  /** `ci select` in the repository; exit code, stdout, stderr. */
  select(args: readonly string[], env?: Record<string, string | undefined>): Promise<Run>;
  readonly cleanup: () => void;
}

export interface Run {
  readonly code: number;
  readonly out: string;
  readonly err: string;
  /** stdout as a plan, for `--format json`. */
  readonly plan: () => SelectPlan;
}

export function selectRepo(files: Readonly<Record<string, string>>): SelectRepo & { base: string } {
  const dir = mkdtempSync(join("/tmp", "squeal-select-"));
  const remote = join(dir, "remote.git");
  execFileSync("git", ["init", "-q", "--bare", "-b", "main", remote]);
  const root = join(dir, "repo");
  mkdirSync(root);
  git(root, ["init", "-q", "-b", "main"]);
  git(root, ["remote", "add", "origin", remote]);
  const commit = (changes: Readonly<Record<string, string | null>>) => {
    for (const [path, text] of Object.entries(changes)) {
      const file = join(root, path);
      if (text === null) rmSync(file);
      else {
        mkdirSync(dirname(file), { recursive: true });
        writeFileSync(file, text);
      }
    }
    git(root, ["add", "-A", "--", ...Object.keys(changes)]);
    git(root, ["commit", "-q", "--allow-empty", "-m", "c"]);
    return git(root, ["rev-parse", "HEAD"]);
  };
  const results = (sha: string, bundle: Partial<ResultsBundle>) => {
    const file = join(dir, `export-${sha}.json.gz`);
    writeFileSync(file, exportOf(sha, bundle));
    const id = git(root, ["hash-object", "-w", file]);
    const tree = execFileSync("git", ["mktree"], {
      cwd: root,
      input: `100644 blob ${id}\tsqueal-results.json.gz\n`,
      encoding: "utf8",
    }).trim();
    return git(root, ["commit-tree", tree, "-m", "results"]);
  };
  const publish: SelectRepo["publish"] = (sha, bundle, where = "remote") => {
    const made = results(sha, bundle);
    if (where === "local") git(root, ["update-ref", `refs/squeal/${sha}`, made]);
    else git(root, ["push", "-q", "origin", `+${made}:refs/squeal/${sha}`]);
  };
  const exportFile: SelectRepo["exportFile"] = (name, sha, bundle) => {
    const file = join(dir, name);
    writeFileSync(file, exportOf(sha, bundle));
    return file;
  };
  const select: SelectRepo["select"] = async (args, env = {}) => {
    let out = "";
    let err = "";
    const io: CliIo = {
      stdout: (t) => {
        out += t;
      },
      stderr: (t) => {
        err += t;
      },
      cwd: root,
      env: { ...process.env, GITHUB_OUTPUT: undefined, GITHUB_BASE_REF: undefined, ...env },
    };
    const code = await ciCommand(["select", ...args], io);
    return { code, out, err, plan: () => JSON.parse(out) as SelectPlan };
  };
  const base = commit(files);
  return {
    dir,
    root,
    remote,
    base,
    commit,
    pushMain: () => {
      git(root, ["push", "-q", "origin", "main"]);
      git(root, ["fetch", "-q", "origin"]);
      git(root, ["remote", "set-head", "origin", "main"]);
    },
    publish,
    exportFile,
    select,
    cleanup: () => rmSync(dir, { recursive: true, force: true }),
  };
}

/** The Rust selector keeps no file saved under another adapter version (row 032-590). */
const ADAPTER_VERSIONS: Readonly<Record<string, string>> = {
  vitest: VITEST_ADAPTER_VERSION,
  "node-test": NODE_TEST_ADAPTER_VERSION,
  jest: JEST_ADAPTER_VERSION,
  pytest: PYTEST_ADAPTER_VERSION,
};

/** A descriptor with `runner`, Node and platform as given, and its runner files. */
export function descriptor(
  project: string,
  runner: string,
  over: Partial<EnvironmentDescriptor> = {},
): EnvironmentDescriptor {
  return {
    keyFormat: 1,
    project,
    runnerName: runner,
    runnerVersion: "1.0.0",
    adapterVersion: ADAPTER_VERSIONS[runner] ?? "1",
    nodeVersion: "v26.13.0",
    platform: "linux",
    arch: "x64",
    installedDependencies: "none",
    env: { names: [], hash: "h" },
    config: {},
    files: [],
    ci: true,
    ...over,
  };
}

export interface ProjectSpec {
  readonly project: string;
  readonly runner?: string;
  readonly patterns?: ExportedTestPatterns;
  readonly descriptor?: Partial<EnvironmentDescriptor>;
  readonly noDescriptor?: boolean;
}

export function environment(spec: ProjectSpec): ExportedEnvironment {
  const runner = spec.runner ?? "vitest";
  return {
    project: spec.project,
    hash: `env-${spec.project}` as EnvironmentHash,
    descriptor: spec.noDescriptor ? null : descriptor(spec.project, runner, spec.descriptor),
    ...(spec.patterns === undefined ? {} : { testPatterns: spec.patterns }),
  };
}

export interface FileSpec {
  readonly project?: string;
  readonly path: string;
  /** Closure paths beside the test file itself. */
  readonly reads?: readonly string[];
  readonly observed?: ObservedEntries;
  readonly ms?: number;
}

export function testFile(spec: FileSpec): ExportedTestFile {
  return {
    project: spec.project ?? "unit",
    path: spec.path,
    key: `k-${spec.path}` as CheckKey,
    closure: { paths: [spec.path, ...(spec.reads ?? [])], complete: false, method: "m" },
    observed: spec.observed ?? {},
  };
}

export function fileResult(spec: FileSpec): ExportedResult {
  return {
    project: spec.project ?? "unit",
    testPath: spec.path,
    kind: "file",
    fullName: null,
    location: null,
    key: `k-${spec.path}` as CheckKey,
    outcome: "pass",
    durationMs: spec.ms ?? 100,
  };
}

/** An export body of `projects` and `files`, each file passing. */
export function bundleOf(
  projects: readonly ProjectSpec[],
  files: readonly FileSpec[],
  over: Partial<ResultsBundle> = {},
): Partial<ResultsBundle> {
  return {
    environments: projects.map(environment),
    testFiles: files.map(testFile),
    results: files.map(fileResult),
    ...over,
  };
}

/** Vitest-like patterns at the root: `**\/*.test.ts`. */
export const TESTS: ExportedTestPatterns = { include: ["**/*.test.ts"], dot: true };
