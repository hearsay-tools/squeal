import { readFileSync } from "node:fs";
import { basename, dirname, extname, isAbsolute, join } from "node:path";
import type { TestProject, Vitest } from "vitest/node";
import type { AbsolutePath } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import { readTsconfigPaths } from "../js-graph/tsconfig.js";
import { type ConfigReads, NO_READS, readsFor } from "./config-reads.js";
import { envFiles, everyEnvFile } from "./env-files.js";
import { type ImportClosure, importClosure, missingCandidates } from "./graph.js";

/**
 * Row 032-614: Vite reads a `tsconfig.json` once and keeps it and every import
 * that its `paths` led. Its own watcher, which Squeal never starts, would drop
 * them. The engine names it too when a file that it extends was edited.
 */
export function isTsconfig(path: AbsolutePath): boolean {
  return /^[tj]sconfig.*\.json$/.test(basename(path));
}

/** Every project's config file and the root's, plus their `configFileDependencies`. */
export function configFiles(vitest: Vitest): Set<AbsolutePath> {
  return collect([vitest.vite.config, ...vitest.projects.map((p) => p.vite.config)]);
}

/**
 * The root's config file and this project's, plus their
 * `configFileDependencies`, never a sibling's (011 C3, task 011-85 R2):
 * Vitest loads each `projects` entry as its own config, so a sibling's file
 * changes no option this project receives.
 */
export function projectConfigFiles(vitest: Vitest, project: TestProject): Set<AbsolutePath> {
  return collect([vitest.vite.config, project.vite.config]);
}

function collect(configs: readonly TestProject["vite"]["config"][]): Set<AbsolutePath> {
  const files = new Set<AbsolutePath>();
  for (const config of configs) {
    if (config.configFile) files.add(config.configFile);
    for (const dep of config.configFileDependencies) files.add(dep);
    // Row 032-614: a tsconfig of any name, which Vite 8.4 is told by path, and its bases.
    const { tsconfig } = config as { readonly tsconfig?: AbsolutePath };
    if (tsconfig) for (const file of readTsconfigPaths(tsconfig, textOf).files) files.add(file);
  }
  return files;
}

function textOf(path: AbsolutePath): string | null {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
}

/**
 * Inputs shared by every test file of a project.
 *
 * Spec 001 D4: Vitest's walk misses "all test files of a project when a setup
 * file, its closure, `globalSetup`, or the config changed". Research Q3:
 * setup files, global setup and config files are in no test file's closure.
 */
export interface ProjectInputs {
  readonly configFiles: ReadonlySet<AbsolutePath>;
  readonly setup: ImportClosure;
  readonly globalSetup: ImportClosure;
  /**
   * Task 001-424: every resolution candidate of the missing targets of both
   * setup closures. A setup file's failed import fails every test file and
   * lies in no test file's closure, so only these re-key them on an add.
   */
  readonly missing: ReadonlySet<AbsolutePath>;
  /** Row 032-1096: `envFiles`, there or not. */
  readonly env: ReadonlySet<AbsolutePath>;
  /** Row 032-1360: what its configuration read as it was loaded, the root's among it. */
  readonly reads: ConfigReads;
}

export async function projectInputs(
  vitest: Vitest,
  project: TestProject,
  worktree: AbsolutePath,
  read: ConfigReads = NO_READS,
): Promise<ProjectInputs> {
  const [setup, globalSetup] = await Promise.all([
    importClosure(project, project.config.setupFiles),
    importClosure(project, globalSetupFiles(project)),
  ]);
  const extensions = resolveExtensions(project);
  const missing = new Set([
    ...missingCandidates(setup, extensions),
    ...missingCandidates(globalSetup, extensions),
  ]);
  const env = envFiles(vitest, project, worktree);
  const reads = readsFor(read, [vitest.vite.config.configFile, project.vite.config.configFile]);
  const configs = projectConfigFiles(vitest, project);
  return { configFiles: configs, setup, globalSetup, missing, env, reads };
}

/** True when a change to `path` affects every test file of the project. */
export function isProjectInput(inputs: ProjectInputs, path: AbsolutePath): boolean {
  return (
    inputs.configFiles.has(path) ||
    inputs.setup.files.has(path) ||
    inputs.globalSetup.files.has(path) ||
    inputs.missing.has(path) ||
    inputs.env.has(path) ||
    inputs.reads.files.has(path)
  );
}

/**
 * Global setup runs once per Vitest instance (`_initializeGlobalSetup` caches
 * it), so a change to it or its closure needs a new instance, like a config
 * change. An env file is read once too (row 032-1096).
 */
export async function recreateTriggers(
  vitest: Vitest,
  worktree: AbsolutePath,
): Promise<Set<AbsolutePath>> {
  const triggers = new Set([...configFiles(vitest), ...everyEnvFile(vitest, worktree)]);
  for (const project of vitest.projects) {
    const closure = await importClosure(project, globalSetupFiles(project));
    const missing = missingCandidates(closure, resolveExtensions(project));
    for (const file of [...closure.files, ...missing]) triggers.add(file);
  }
  return triggers;
}

/** Resolved `globalSetup` entries; Vitest types them as a string or a list. */
export function globalSetupFiles(project: {
  readonly config: Pick<TestProject["config"], "globalSetup">;
}): AbsolutePath[] {
  const entries = project.config.globalSetup;
  return typeof entries === "string" ? [entries] : [...entries];
}

/** Where Vitest keeps the snapshot file of a test file. */
export function snapshotPath(project: TestProject, testFile: AbsolutePath): AbsolutePath {
  const resolveSnapshotPath = project.config.snapshotOptions.resolveSnapshotPath;
  if (resolveSnapshotPath) {
    return resolveSnapshotPath(testFile, ".snap", { config: project.serializedConfig });
  }
  return join(dirname(testFile), "__snapshots__", `${basename(testFile)}.snap`);
}

/** `resolve.extensions` of the environment tests run in (`ssr`, see `importClosure`). */
export function resolveExtensions(project: TestProject): readonly string[] {
  return (project.vite.environments.ssr?.config ?? project.vite.config).resolve.extensions;
}

/**
 * Row 032-700: whether an extension that any environment of the project adds
 * to an import has several parts, such as `.web.js`. Until that row a running
 * Vitest could keep `./foo` at `foo.js` after `foo.web.js` came, and stored
 * the result under the key that names `foo.web.js`. The environment of such a
 * project has a mark (`canonicalConfig`), so those results are not believed.
 * `vitest-ci.cjs` asks the same for a recorded run.
 */
export function longerExtensions(project: TestProject): boolean {
  const { config, environments } = project.vite;
  return [config, ...Object.values(environments).map((e) => e.config)].some(({ resolve }) =>
    resolve.extensions.some((e) => e !== "" && extname(`x${e}`) !== e),
  );
}

/**
 * Row 032-718: whether a setting can lead an import of the project to a file
 * of any name: `tsconfig` paths, a plugin of the project's that resolves, or an
 * alias for one file. Until that row a running Vitest could keep such an import
 * where it led before a file came, and stored the result under the key that
 * names the new file. As `longerExtensions`, it marks the environment.
 */
export function leadsImports(project: TestProject): boolean {
  const { config, environments } = project.vite;
  return [config, ...Object.values(environments).map((e) => e.config)].some(
    ({ resolve, plugins }) =>
      resolve.tsconfigPaths === true ||
      plugins.some((p) => p.resolveId !== undefined && !BUNDLED_PLUGIN.test(p.name)) ||
      resolve.alias.some(namesOneFile),
  );
}

/**
 * Row 032-788: whether a worker evaluates a setup file of the project again
 * for its next test file, finding it by its URL: from Vitest 5 on, without
 * isolation, outside a vm pool and a browser. Until that row a walk could give
 * the file another URL, and the next tests ran without its hooks. A file under
 * `node_modules` is never walked. As `longerExtensions`, it marks the environment.
 */
export function repeatsSetup(project: TestProject): boolean {
  const { isolate, pool, browser, setupFiles } = project.config;
  return (
    Number.parseInt(project.vitest.version, 10) >= 5 &&
    isolate === false &&
    pool !== "vmThreads" &&
    pool !== "vmForks" &&
    browser?.enabled !== true &&
    setupFiles.some((file) => !file.includes("node_modules"))
  );
}

/** The plugins that Vite, Vitest and Squeal add themselves. */
const BUNDLED_PLUGIN = /^(?:alias|vitest|(?:vite|vitest|builtin|squeal):.*)$/;

/** Whether an alias leads to a file that has another name than the import. */
function namesOneFile({ find, replacement }: { find: string | RegExp; replacement: string }) {
  if (!isAbsolute(replacement) || replacement.includes("/node_modules/")) return false;
  const target = basename(replacement);
  if (typeof find !== "string") return !/^(?:\$\d+)?$/.test(target) && /[.$]/.test(target);
  const stem = (name: string) => basename(name, extname(name));
  return extname(target) !== "" && stem(target) !== stem(find);
}

export function findProject(vitest: Vitest, testFile: TestFileRef): TestProject {
  const project = vitest.projects.find((p) => p.name === testFile.project);
  if (!project) {
    throw new Error(
      `vitest adapter: project "${testFile.project}" not found for ${testFile.path}; known: ${vitest.projects.map((p) => JSON.stringify(p.name)).join(", ")}`,
    );
  }
  return project;
}
