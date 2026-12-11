import { compare } from "../fs/compare.js";
import { KEY_FORMAT_VERSION } from "../keys/key-format.js";
import { DEFAULT_SHARED_REF } from "../shared/refs.js";
import {
  absolutePathOfFile,
  type ExportedEnvironment,
  type ExportedResult,
  type ExportedStartup,
  type ExportedTestFile,
  type ResultsBundle,
} from "../store/transfer-bundle.js";
import type { AbsolutePath, ProjectName, RelativePath } from "../types/common.js";
import type { JobProjects } from "./export-bundle.js";
import { inputsOfConfig, isInvalid, type ToTree } from "./select-compare.js";
import { fileKey, notKept, type Prover, prover, rulesOf } from "./select-keep.js";
import { type LoadContext, loadGiven } from "./select-load.js";

/*
 * Spec 018 D40 item 1 (row 018-93): `ci export --carry`. A file an earlier
 * push's export passed is carried into this push's export when it did not
 * run here, the plan kept it, and the earlier export proves its inputs
 * unchanged at this commit by the keep rule `ci select` applies (D37 item
 * 4, `notKept`), by commit diff or through its `carryState` when its commit
 * is gone. A project this job keyed must have kept its environment hash;
 * one it did not takes the earlier environment, its runner and start-up
 * files unchanged (part of the keep rule). Failures are never carried:
 * every file a part holds, passed or failed, is this run's to give.
 */

export interface CarryInput {
  readonly root: AbsolutePath;
  /** Where relative `--carry` files are. */
  readonly cwd: string;
  /** This checkout's tree (`headTree`). */
  readonly tree: ToTree;
  /** This run's export; empty when no part ran. */
  readonly bundle: ResultsBundle;
  /** Every project's environment and start-up paths this job keyed. */
  readonly job: JobProjects;
  /** Every test file path a part holds, in any project: never carried. */
  readonly ran: ReadonlySet<RelativePath>;
  /** `--select`: per non-full project, the files the plan kept; `null` without a plan. */
  readonly kept: ReadonlyMap<ProjectName, ReadonlySet<RelativePath>> | null;
  /** `--carry` files, in order: the first that proves a file gives it. */
  readonly carry: readonly string[];
}

export interface Carried {
  readonly bundle: ResultsBundle;
  /** Test files carried. */
  readonly carried: number;
  /** For a person, one line each: exports not used, files not carried by reason. */
  readonly lines: readonly string[];
}

/** One file taken from an earlier export, with its rows and the environment it was keyed in. */
interface Taken {
  readonly file: ExportedTestFile;
  readonly results: readonly ExportedResult[];
  readonly environment: ExportedEnvironment;
  readonly startup: ExportedStartup | undefined;
}

/** `input.bundle` with the files `input.carry` proves unchanged here (D40). */
export async function carryForward(input: CarryInput): Promise<Carried> {
  const lines: string[] = [];
  const { tree } = input;
  const loaded = isInvalid(tree.config) ? tree.config.invalid : inputsOfConfig(tree.config.config);
  if (typeof loaded === "string") {
    lines.push(`carried nothing: this commit's config does not load (${loaded})`);
    return { bundle: input.bundle, carried: 0, lines };
  }
  const toRules = rulesOf(loaded);
  const provers: Prover[] = [];
  for (const spec of input.carry) {
    const p = await proverOf(input, spec, toRules, lines);
    if (p !== null) provers.push(p);
  }
  const taken = new Map<string, Taken>();
  const skipped = { environment: 0, changed: 0 };
  for (const p of provers) {
    for (const file of p.bundle.testFiles) {
      const key = fileKey(file.project, file.path);
      if (taken.has(key) || !mayCarry(input, file)) continue;
      const environment = environmentFor(input, p.bundle, file.project, taken);
      if (environment === null) {
        skipped.environment++;
        continue;
      }
      if (notKept(p, file.project, file.path, toRules) !== null) {
        skipped.changed++;
        continue;
      }
      const results = p.bundle.results.filter(
        (r) => r.project === file.project && r.testPath === file.path,
      );
      if (absolutePathOfFile(file, results) !== null) continue;
      const startup = p.bundle.observedStartup.find((s) => s.project === file.project);
      taken.set(key, { file, results, environment, startup });
    }
  }
  if (skipped.changed > 0)
    lines.push(`not carried: ${files(skipped.changed)} whose inputs changed`);
  if (skipped.environment > 0) {
    lines.push(`not carried: ${files(skipped.environment)} keyed in another environment`);
  }
  const discovery = provers.find((p) => p.bundle.projectDiscovery !== undefined)?.bundle;
  const bundle = merged(input, [...taken.values()], discovery?.projectDiscovery);
  return { bundle, carried: taken.size, lines };
}

const files = (n: number) => `${n} test file${n === 1 ? "" : "s"}`;

/** The prover of one `--carry` export, or `null` with the line saying why it carries nothing. */
async function proverOf(
  input: CarryInput,
  spec: string,
  toRules: ReturnType<typeof rulesOf>,
  lines: string[],
): Promise<Prover | null> {
  const warnings: string[] = [];
  const ctx: LoadContext = {
    root: input.root,
    options: {
      root: input.root,
      cwd: input.cwd,
      base: null,
      to: input.tree.commit,
      exports: [spec],
      env: {},
    },
    tree: input.tree,
    base: null,
    line: [],
    prefix: DEFAULT_SHARED_REF,
    warnings,
    fallback: [],
  };
  const { bundle, comparison, summary } = await loadGiven(ctx, spec);
  const not = (why: string) => {
    lines.push(`--carry ${spec}: ${why}; carried nothing from it`);
    return null;
  };
  if (bundle === null || comparison === null) {
    return not(summary.ignored ?? warnings.join("; ") ?? "not read");
  }
  if (bundle.header.keyFormat !== KEY_FORMAT_VERSION) {
    return not(
      `key format ${bundle.header.keyFormat}; this Squeal keys with ${KEY_FORMAT_VERSION}`,
    );
  }
  if (comparison.trigger !== null) return not(comparison.trigger);
  if (typeof comparison.inputs === "string") return not(comparison.inputs);
  return prover(bundle, comparison, comparison.inputs, toRules);
}

/** Whether no part ran `file` and the plan, if any, kept it. */
function mayCarry(input: CarryInput, file: ExportedTestFile): boolean {
  if (input.ran.has(file.path)) return false;
  if (input.kept === null) return true;
  return input.kept.get(file.project)?.has(file.path) === true;
}

/**
 * The environment a file of `project` from `bundle` is carried under, or
 * `null` when it may not be: this job's when it keyed the project, the
 * earlier hash equal; else the earlier export's, the same as any file of
 * the project already carried.
 */
function environmentFor(
  input: CarryInput,
  bundle: ResultsBundle,
  project: ProjectName,
  taken: ReadonlyMap<string, Taken>,
): ExportedEnvironment | null {
  const earlier = bundle.environments.find((e) => e.project === project);
  if (earlier === undefined) return null;
  const here = input.job.environments.find((e) => e.project === project);
  if (here !== undefined) return here.hash === earlier.hash ? here : null;
  for (const t of taken.values()) {
    if (t.file.project === project && t.environment.hash !== earlier.hash) return null;
  }
  return earlier;
}

/**
 * `input.bundle` with `taken` added, and `discovery` (D36) when this run
 * recorded none, so the next push still tells a new project.
 */
function merged(
  input: CarryInput,
  taken: readonly Taken[],
  discovery: ResultsBundle["projectDiscovery"],
): ResultsBundle {
  const { bundle } = input;
  if (taken.length === 0) return bundle;
  const own = new Map<string, { file: ExportedTestFile; results: ExportedResult[] }>();
  for (const file of bundle.testFiles)
    own.set(fileKey(file.project, file.path), { file, results: [] });
  for (const r of bundle.results) own.get(fileKey(r.project, r.testPath))?.results.push(r);
  const all = [
    ...own.values(),
    ...taken.map((t) => ({ file: t.file, results: [...t.results] })),
  ].sort((a, b) => compare(a.file.project, b.file.project) || compare(a.file.path, b.file.path));
  const environments = new Map(bundle.environments.map((e) => [e.project, e] as const));
  const startup = new Map(bundle.observedStartup.map((s) => [s.project, s] as const));
  for (const t of taken) {
    const project = t.file.project;
    if (environments.has(project)) continue;
    environments.set(project, t.environment);
    const jobStartup = input.job.observedStartup.find((s) => s.project === project);
    const here = input.job.environments.some((e) => e.project === project);
    const paths = here ? jobStartup : t.startup;
    if (paths !== undefined) startup.set(project, paths);
  }
  const byProject = <T extends { readonly project: ProjectName }>(map: Map<ProjectName, T>) =>
    [...map.values()].sort((a, b) => compare(a.project, b.project));
  return {
    ...bundle,
    environments: byProject(environments),
    testFiles: all.map(({ file }) => file),
    observedStartup: byProject(startup),
    results: all.flatMap(({ results }) => results),
    ...(bundle.projectDiscovery === undefined && discovery !== undefined
      ? { projectDiscovery: discovery }
      : {}),
  };
}
