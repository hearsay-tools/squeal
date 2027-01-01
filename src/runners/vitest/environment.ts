import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import type { TestProject } from "vitest/node";
import { coverageMarker } from "../../core/code/coverage/record.js";
import { compare } from "../../core/fs/compare.js";
import type { WorktreePaths } from "../../core/fs/worktree-paths.js";
import type { AbsolutePath, RelativePath } from "../../core/types/common.js";
import type { FileImports, RunnerEnvironment } from "../../core/types/runner.js";
import { type ConfigReads, foundBy, namesOf } from "./config-reads.js";
import { isEnvFile } from "./env-files.js";
import { fileImports, importClosure } from "./graph.js";
import {
  globalSetupFiles,
  leadsImports,
  longerExtensions,
  type ProjectInputs,
  repeatsSetup,
} from "./project.js";

export interface EnvironmentContext {
  readonly paths: WorktreePaths;
  readonly runnerVersion: string;
  readonly adapterVersion: string;
  /**
   * What the runtime-input recorder added to the workers' env (task
   * 001-132), left out of the resolved config: its directory differs per
   * instance, and Vitest copies the `env` option into a root project's config.
   */
  readonly injected?: Readonly<Record<string, string>>;
  /**
   * Squeal's coverage provider, when the instance runs with it (spec 015
   * D8, row 015-11): its coverage options are keyed as a stable marker.
   */
  readonly coverage?: AbsolutePath;
  /** Spec 020 D12: the instance measures the processes its tests start; the marker says so. */
  readonly children?: boolean;
}

/**
 * Runner-side environment hash inputs of one project.
 *
 * Spec 001 D3: "the resolved Vitest config, the contents of the config file
 * and its `configFileDependencies`, the closure of every `setupFiles` and
 * `globalSetup` entry". The adapter lists the files, and every resolution
 * candidate of a missing import of those closures, as a test file's closure
 * does (task 001-424); the core hashes them, a missing one as absent.
 */
export function projectEnvironment(
  project: TestProject,
  inputs: ProjectInputs,
  context: EnvironmentContext,
): RunnerEnvironment {
  const { paths } = context;
  const { dir, root } = project.config;
  const from = resolve(paths.root, dir || root) as AbsolutePath;
  const filtersFrom = from === paths.root ? "" : paths.toRelative(from);
  return {
    project: project.name,
    runnerName: "vitest",
    runnerVersion: context.runnerVersion,
    adapterVersion: context.adapterVersion,
    resolvedConfig: canonicalConfig(
      {
        serializedConfig: project.serializedConfig,
        config: project.config,
        longerExtensions: longerExtensions(project),
        leadsImports: leadsImports(project),
        repeatsSetup: repeatsSetup(project),
        reads: inputs.reads,
      },
      paths,
      context.injected,
      context.coverage,
      context.children,
    ),
    files: relativeFiles(
      [
        ...inputs.configFiles,
        ...inputs.setup.files,
        ...inputs.globalSetup.files,
        ...inputs.missing,
        // Row 032-1096: only one that is there, so a project without any keeps its keys.
        ...[...inputs.env, ...inputs.reads.files].filter(isEnvFile),
      ],
      paths,
    ),
    optionalFiles: [
      ...new Set([...relativeFiles(inputs.env, paths), ...namesOf(inputs.reads, paths)]),
    ].sort(compare),
    ...(filtersFrom === null ? {} : { filtersFrom }),
  };
}

/** The project files among `inputs`, relative and sorted. */
function relativeFiles(inputs: Iterable<AbsolutePath>, paths: WorktreePaths): RelativePath[] {
  const files = new Set<RelativePath>();
  for (const file of inputs) {
    const rel = paths.toRelative(file);
    if (rel !== null && paths.isProjectFile(file)) files.add(rel);
  }
  return [...files].sort(compare);
}

/** What `canonicalConfig` reads of a project: one that is open, or one `squeal ci record` kept. */
export interface ConfiguredProject {
  readonly serializedConfig: TestProject["serializedConfig"];
  readonly config: Pick<TestProject["config"], "globalSetup">;
  /** `longerExtensions` of `project.ts`. */
  readonly longerExtensions: boolean;
  /** `leadsImports` of `project.ts`. */
  readonly leadsImports: boolean;
  /** `repeatsSetup` of `project.ts`. */
  readonly repeatsSetup: boolean;
  /** Row 032-1360. Absent where nobody saw them: in a recorded run. */
  readonly reads?: ConfigReads;
}

/**
 * Canonical JSON of the config tests receive (`serializedConfig`), plus
 * `globalSetup`, which runs in the main process and is not serialized.
 * `sequence.seed` is dropped: Vitest draws it from the clock on every start.
 * Keys sorted, absolute paths relativized to the worktree root. The env the
 * recorder added (`injected`) is left out, and so is its `--import` or
 * `--require` ahead of a project's own `NODE_OPTIONS` (tasks 001-132, 001-390). So are `disableColors`
 * (Vitest 5) and `isAgent` (Vitest 4): std-env's agent detection, which
 * workers read only to turn colours off; keyed, they made the launching
 * harness re-key every check (task 001-260). What `CI` sets stays keyed:
 * `allowOnly` and `browser.*` change outcomes. `maxWorkers` is dropped too:
 * each tier runs at its grant, under the project's own value (D11 Capacity,
 * task 001-378), and worktrees with different grants share results. With
 * Squeal's own coverage provider (`coverage`, spec 015 D8) the coverage
 * options are its name and version alone: its reports directory is a temp
 * directory of each instance, and a record is current exactly when its
 * result is (row 015-11). With `children` the marker says so (020 D12): its
 * tests can see `NODE_V8_COVERAGE`. Only a project with `longerExtensions`
 * has that field (row 032-700), and `leadsImports` and
 * `repeatsSetup` alike (rows 032-718 and 032-788), and `found` with what the
 * configuration asked for (row 032-1360); every other keeps its keys.
 */
export function canonicalConfig(
  project: ConfiguredProject,
  paths: WorktreePaths,
  injected: Readonly<Record<string, string>> = {},
  coverage?: AbsolutePath,
  children = false,
): string {
  const {
    sequence,
    env,
    coverage: covering,
    disableColors: _colors,
    isAgent: _agent,
    maxWorkers: _workers,
    ...config
  } = project.serializedConfig as typeof project.serializedConfig & { isAgent?: unknown };
  const { seed: _seed, ...stableSequence } = sequence;
  const found = project.reads === undefined ? null : foundBy(project.reads, paths);
  return JSON.stringify(
    canonicalize(
      {
        ...config,
        coverage:
          coverage !== undefined && covering.customProviderModule === coverage
            ? coverageMarker(children)
            : covering,
        ...(env === undefined ? {} : { env: withoutInjected(env, injected) }),
        sequence: stableSequence,
        globalSetup: globalSetupFiles(project),
        ...(project.longerExtensions ? { longerExtensions: true } : {}),
        ...(project.leadsImports ? { leadsImports: true } : {}),
        ...(project.repeatsSetup ? { repeatsSetup: true } : {}),
        ...(found === null ? {} : { found }),
      },
      paths,
    ),
  );
}

function withoutInjected(
  env: Readonly<Record<string, unknown>>,
  injected: Readonly<Record<string, string>>,
): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  const recorder = recorderOf(injected.NODE_OPTIONS);
  for (const [key, value] of Object.entries(env)) {
    if (injected[key] !== undefined && value === injected[key]) continue;
    const option = key === "NODE_OPTIONS" && typeof value === "string" ? leading(value) : null;
    if (option !== null && recorder !== null && recorderOf(option.token) === recorder) {
      out[key] = option.rest;
    } else {
      out[key] = value;
    }
  }
  return out;
}

/** The leading `--import "…"` or `--require "…"` of a `NODE_OPTIONS`, and what follows it. */
function leading(options: string): { readonly token: string; readonly rest: string } | null {
  const token = options.match(/^--(?:import|require) "[^"]*"/)?.[0];
  return token === undefined || options[token.length] !== " "
    ? null
    : { token, rest: options.slice(token.length + 1) };
}

/** The recorder file a leading `--import` or `--require` names, a `file:` URL as its path. */
function recorderOf(options: string | undefined): string | null {
  const value = options?.match(/^--(?:import|require) "([^"]*)"/)?.[1];
  if (value === undefined) return null;
  try {
    return value.startsWith("file:") ? fileURLToPath(value) : value;
  } catch {
    return null;
  }
}

function canonicalize(value: unknown, paths: WorktreePaths): unknown {
  if (typeof value === "string") return paths.relativizeText(value);
  if (value instanceof RegExp) return value.toString();
  if (Array.isArray(value)) return value.map((v) => canonicalize(v, paths));
  if (value !== null && typeof value === "object") {
    const entries = Object.entries(value)
      .filter(([, v]) => v !== undefined && typeof v !== "function")
      .sort(([a], [b]) => compare(a, b))
      .map(([k, v]) => [k, canonicalize(v, paths)]);
    return Object.fromEntries(entries);
  }
  return value;
}

/**
 * Spec 015 D11 (review 0.1.415 B3, R2-N1): what the setup chains of
 * `project` are read from, in no hash. `roots`: its config files,
 * `setupFiles` and `globalSetup` entries, which the runner loads first.
 * `imports`: the edges of the setup and global setup walks, and of a walk
 * of the config files through the same transform, by the bytes Vite read
 * (`readHash`). A file no transform reads has none, so no chain passes it.
 */
export async function environmentGraph(
  configs: readonly AbsolutePath[],
  project: TestProject,
  inputs: ProjectInputs,
  paths: WorktreePaths,
  readHash: (file: AbsolutePath) => string | undefined,
): Promise<Pick<RunnerEnvironment, "imports" | "roots">> {
  const roots = new Set<RelativePath>();
  for (const file of [...configs, ...project.config.setupFiles, ...globalSetupFiles(project)]) {
    const rel = paths.isProjectFile(file) ? paths.toRelative(file) : null;
    if (rel !== null) roots.add(rel);
  }
  const walks = [inputs.setup, inputs.globalSetup, await importClosure(project, configs)];
  const shared = new Map<AbsolutePath, FileImports>();
  return {
    imports: [...new Set(walks.flatMap((walk) => fileImports(walk, paths, readHash, shared)))],
    roots: [...roots].sort(compare),
  };
}
