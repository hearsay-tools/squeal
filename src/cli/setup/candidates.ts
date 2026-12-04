import { posix } from "node:path";
import { resolveGroups, selects } from "../../core/daemon/check-groups.js";
import { globToRegExp } from "../../core/keys/glob.js";
import type { Policy } from "../../core/types/policy.js";
import { type ConfigKey, kindOfProject, RUNNER_KINDS } from "../../core/types/runner-kinds.js";
import { parseTestScript } from "../node-test-seed.js";
import {
  type BuildOutputCandidate,
  buildOutputCandidates,
  evidencedFiles,
  testsBuildOutput,
} from "./build-outputs.js";
import { excludeInto } from "./exclude.js";
import type { ExcludeProposal, Runners, SlowFacts, SlowGroup } from "./plan.js";
import { type Manifest, type RepoFacts, scriptsOf } from "./repo.js";

/*
 * Spec 005 D3, "Slow tests and build-output tests", steps 1 and 2: slow
 * candidates from static evidence, grouped by directory, checked against hand
 * declarations in `research/wave-0-checks.md` 7. A group whose tests name a
 * build output is an exclude candidate (row 005-70): Squeal covers no test of
 * a build output (004 goal 8), so no artifact is proposed as an input.
 */

/** The npm scripts whose test files are slow candidates (D3 step 1). */
const SLOW_SCRIPTS = ["test:e2e", "e2e", "test:integration", "test:package"];
const NODE_TEST = "node:test project";
/** The directory segments whose packages are fixtures or docs, as `lint.ts` skips them. */
const SKIPPED_SEGMENTS = new Set(["fixture", "fixtures", "__fixtures__", "docs"]);

export async function slowCandidates(
  facts: RepoFacts,
  policy: Policy,
  runners: Runners,
): Promise<SlowFacts> {
  const all = runners.nodeTest.map((p) => ({
    name: p.name,
    files: facts.tracked.filter(globMatcher(p.include.map((g) => posix.join(p.cwd, g)))),
    slow: policy.nodeTest.some((q) => q.name === p.name && q.slow === true),
  }));
  const runs = runsOf(facts, policy, runners, all);
  const vitest = new Set(runs.filter((r) => r.runner === "vitest").map((r) => r.path));
  const isVitest = (file: string) => vitest.has(file);
  // 019 D1: a `checks` group already says when its files run; none is a candidate.
  const owned = checksOwned(policy, runs);
  const projects = all.map((p) => ({ ...p, files: p.files.filter((f) => !owned(f)) }));
  // Review wave-39 B1: an exclude glob is bounded by every file it removes, owned ones too.
  const fullUniverse = [...new Set([...facts.testFiles.paths, ...all.flatMap((p) => p.files)])];
  const universe = fullUniverse.filter((f) => !owned(f));
  const reasons = new Map<string, Set<string>>();
  const add = (file: string, why: string) => {
    reasons.set(file, (reasons.get(file) ?? new Set()).add(why));
  };
  for (const file of universe) {
    if (file.split("/").slice(0, -1).includes("e2e")) add(file, "under a directory named e2e");
    if (posix.basename(file).includes(".e2e.")) add(file, "named *.e2e.*");
  }
  const unresolvedScripts = slowScripts(facts, universe, add);
  for (const p of projects) for (const file of p.files) add(file, `${NODE_TEST} ${p.name}`);

  const declared = globMatcher(policy.slow.include);
  const slowProject = new Set(projects.filter((p) => p.slow).flatMap((p) => p.files));
  const isDeclared = (file: string) => declared(file) || slowProject.has(file);
  for (const file of universe) if (isDeclared(file)) add(file, "declared slow");

  const byDir = new Map<string, string[]>();
  for (const file of [...reasons.keys()].sort()) {
    const dir = posix.dirname(file);
    byDir.set(dir, [...(byDir.get(dir) ?? []), file]);
  }
  const outputs = new Map<string, BuildOutputCandidate[]>();
  for (const [dir, files] of byDir) {
    outputs.set(dir, (await buildOutputCandidates(facts, dir, files)).filter(testsBuildOutput));
  }
  const evidenced = new Set([...outputs.values()].flatMap(evidencedFiles));
  const groups: SlowGroup[] = [];
  for (const [dir, files] of byDir) {
    const why = [...new Set(files.flatMap((f) => [...(reasons.get(f) ?? [])]))];
    groups.push({
      dir,
      files,
      reasons: why,
      // 005-04: a node:test project alone is not a slow group (cezarion's `test/unit`).
      defaultSlow: why.some((r) => !r.startsWith(NODE_TEST)),
      declaredSlow: files.some(isDeclared),
      declaredInputs: inputsFor(policy, files),
      buildOutputs: outputs.get(dir) ?? [],
      exclude: excludeProposal(dir, files, evidenced, fullUniverse, runners, isVitest),
    });
  }
  return { groups, unresolvedScripts };
}

/**
 * Adds the files each slow npm script runs, and returns the scripts whose
 * files it cannot name. Row 005-150: a package under a fixture or docs
 * directory is no script of this repository's, so it is skipped.
 */
function slowScripts(
  facts: RepoFacts,
  universe: readonly string[],
  add: (file: string, why: string) => void,
): string[] {
  const known = new Set(universe);
  const unresolved: string[] = [];
  for (const manifest of facts.manifests) {
    if (manifest.dir.split("/").some((s) => SKIPPED_SEGMENTS.has(s))) continue;
    for (const [name, text] of scriptsOf(manifest)) {
      if (!SLOW_SCRIPTS.includes(name)) continue;
      const where = `${manifest.dir || "."}:${name}`;
      const files = scriptFiles(facts, manifest, name, universe, 0);
      if (files === null) unresolved.push(`${where} = ${text}`);
      // Only files Squeal validates: a fixture package's own scripts name none of them.
      else for (const file of files) if (known.has(file)) add(file, `run by npm script ${where}`);
    }
  }
  return unresolved;
}

type NodeTestFiles = readonly { readonly name: string; readonly files: readonly string[] }[];

/** One run of a test file, as a `checks` group selects it (019 D1); `project` `null` when unknown. */
interface Run {
  readonly runner: ConfigKey;
  readonly project: string | null;
  readonly path: string;
}

/**
 * Each runner, project and test file setup can prove (005 D3 as amended
 * 2026-12-04, review wave-39 B2, B3): each node:test project's files; a
 * Vitest listing's entries, all Vitest's; a store row by its project's
 * runner, a configured or seeded `nodeTest`, `pytest` or `jest` entry's
 * name, else Vitest (003 D7). A guess from Vitest's config or defaults names
 * no project and leaves out what a node:test project selects, so no
 * node:test file goes in `vitest.exclude`.
 */
function runsOf(
  facts: RepoFacts,
  policy: Policy,
  runners: Runners,
  nodeTest: NodeTestFiles,
): Run[] {
  const runs: Run[] = nodeTest.flatMap((p) =>
    p.files.map((path) => ({ runner: "nodeTest" as const, project: p.name, path })),
  );
  const { source, entries, paths } = facts.testFiles;
  if (entries !== undefined) {
    const seeded = new Set(runners.nodeTest.map((p) => p.name));
    for (const { project, path } of entries) {
      const runner: ConfigKey =
        source === "vitest"
          ? "vitest"
          : seeded.has(project)
            ? "nodeTest"
            : RUNNER_KINDS[kindOfProject(policy, project)].key;
      runs.push({ runner, project, path });
    }
    return runs;
  }
  const node = new Set(nodeTest.flatMap((p) => p.files));
  for (const path of paths)
    if (!node.has(path)) runs.push({ runner: "vitest", project: null, path });
  return runs;
}

/**
 * Whether test groups of `policy.checks` own a file (019 D1): each of its
 * runs, as the daemon's selector (`selects`) picks it by runner, project and
 * `tests` globs. A run of no known project is owned only by a group that
 * names none.
 */
function checksOwned(policy: Policy, runs: readonly Run[]): (file: string) => boolean {
  const groups = resolveGroups(policy).filter((g) => g.index !== null);
  const owns = ({ runner, project, path }: Run) =>
    groups.some(
      ({ select }) =>
        (project !== null || (select.kind === "tests" && select.project === null)) &&
        selects(select, { kind: "test", runner, project: project ?? "", path }),
    );
  const byPath = new Map<string, boolean>();
  for (const run of runs) byPath.set(run.path, (byPath.get(run.path) ?? true) && owns(run));
  return (file) => byPath.get(file) === true;
}

/**
 * Wave 13 B1: the exclude a group's evidence bounds, `null` when none of its
 * files names a build output. The directory glob only when every test file it
 * selects is evidenced, descendants and other groups' files included; else
 * the evidenced files by path, the rest kept as slow candidates.
 */
function excludeProposal(
  dir: string,
  files: readonly string[],
  evidenced: ReadonlySet<string>,
  universe: readonly string[],
  runners: Runners,
  isVitest: (file: string) => boolean,
): ExcludeProposal | null {
  const named = files.filter((f) => evidenced.has(f));
  if (named.length === 0) return null;
  const glob = dir === "" ? "**" : `${dir}/**`;
  const selected = universe.filter(globMatcher([glob]));
  const globs = selected.every((f) => evidenced.has(f)) ? [glob] : named;
  return {
    globs,
    into: globs.flatMap((g) =>
      excludeInto(runners, g, selected.filter(globMatcher([g])), isVitest),
    ),
    kept: files.filter((f) => !named.includes(f)),
  };
}

/**
 * The test files an npm script runs, when a static rule resolves it:
 * `node [flags] --test <globs>`, `npm run <script> [-w <package>]`, or
 * `vitest run <paths>`. `null` otherwise.
 */
function scriptFiles(
  facts: RepoFacts,
  manifest: Manifest,
  name: string,
  universe: readonly string[],
  depth: number,
): string[] | null {
  const text = scriptsOf(manifest).find(([n]) => n === name)?.[1];
  if (text === undefined || depth > 4) return null;
  const parsed = parseTestScript(text);
  if (parsed !== null && typeof parsed !== "string") {
    return facts.tracked.filter(
      globMatcher(parsed.include.map((g) => posix.join(manifest.dir, g))),
    );
  }
  const npm = /^npm run (\S+)(?: (?:-w|--workspace)(?: |=)(\S+))?\s*$/.exec(text);
  if (npm !== null) {
    const target = npm[2] === undefined ? manifest : packageNamed(facts, npm[2]);
    return target === null
      ? null
      : scriptFiles(facts, target, npm[1] as string, universe, depth + 1);
  }
  const vitest = /^vitest run((?: [^-\s]\S*)+)\s*$/.exec(text);
  if (vitest !== null) {
    const prefixes = (vitest[1] as string)
      .trim()
      .split(/\s+/)
      .map((p) => posix.join(manifest.dir, p));
    return universe.filter((file) =>
      prefixes.some((p) => file === p || file.startsWith(`${p.replace(/\/$/, "")}/`)),
    );
  }
  return null;
}

/** A workspace package by its `name`, or by its directory. */
function packageNamed(facts: RepoFacts, name: string): Manifest | null {
  return (
    facts.manifests.find((m) => m.value.name === name) ??
    facts.manifests.find((m) => m.dir === name.replace(/^\.\//, "").replace(/\/$/, "")) ??
    null
  );
}

/** The `inputs` globs that apply to any of `files` (001 D11: a list applies to every file). */
function inputsFor(policy: Policy, files: readonly string[]): string[] {
  const { inputs } = policy;
  if (Array.isArray(inputs)) return [...(inputs as readonly string[])];
  const out: string[] = [];
  for (const [testGlob, globs] of Object.entries(inputs as Record<string, readonly string[]>)) {
    if (files.some(globMatcher([testGlob]))) out.push(...globs.filter((g) => !out.includes(g)));
  }
  return out;
}

/** A matcher for globs that never throws: a glob Squeal cannot compile matches nothing. */
function globMatcher(globs: readonly string[]): (path: string) => boolean {
  const patterns = globs.flatMap((glob) => {
    try {
      return [globToRegExp(glob)];
    } catch {
      return [];
    }
  });
  return (path) => patterns.some((pattern) => pattern.test(path));
}
