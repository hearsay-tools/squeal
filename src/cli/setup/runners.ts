import { homedir } from "node:os";
import { posix } from "node:path";
import { POLICY_FILE } from "../../core/daemon/policy.js";
import { vitestBelowRoot, vitestDetected } from "../../core/daemon/runner.js";
import { resolveCommonDir } from "../../core/fs/git-layout.js";
import { isRecord } from "../../core/fs/json.js";
import {
  containerConsentFor,
  isTargetConsented,
  loadContainerConsent,
} from "../../core/runner-host/container/consent.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { NodeTestProject, Policy } from "../../core/types/policy.js";
import { type NodeTestSeed, seedNodeTest } from "../node-test-seed.js";
import type { JestRunners } from "./jest.js";
import type { NodeTestLeftOut, PlanContainer, PytestOverlap, Runners, Warmup } from "./plan.js";
import type { PytestRunner } from "./pytest.js";
import type { RepoFacts } from "./repo.js";
import { projectFiles } from "./test-globs.js";

/*
 * The plan's runners (005 D3 step 2 as amended 2026-10-22, rows 005-79 and
 * 005-80): Vitest as 003 D7 detects it, so the plan and the daemon agree,
 * and what the config leaves out or runs twice, each with its fix.
 */

/** A node:test project as the plan reads it: declared, or what `squeal init` would seed. */
export type PlanNodeTestProject = Pick<
  NodeTestProject,
  "name" | "cwd" | "include" | "exclude" | "argv"
> & {
  readonly source: "config" | "seed";
};

/**
 * The node:test projects the config declares, else those `squeal init` would
 * seed; and, while it declares none, the `node --test` scripts it leaves out
 * with the seed's notes and templates (003 D1). `nodeTest: []` leaves out
 * the scripts the seed takes too, each with its entry as the template.
 */
export function nodeTestProjects(
  facts: RepoFacts,
  policy: Policy,
  raw: unknown,
): { readonly projects: readonly PlanNodeTestProject[]; readonly leftOut: NodeTestLeftOut } {
  const declared = isRecord(raw) && "nodeTest" in raw;
  if (declared && policy.nodeTest.length > 0) {
    return {
      projects: policy.nodeTest.map((p) => ({ ...p, source: "config" as const })),
      leftOut: { notes: [], templates: [] },
    };
  }
  const seed = seeded(facts.root);
  const refused = seed.notes.filter((note) => !note.startsWith(SEEDED));
  if (!declared) {
    return {
      projects: seed.projects.map((p) => ({ ...p, source: "seed" as const })),
      leftOut: { notes: refused, templates: seed.templates },
    };
  }
  return {
    projects: [],
    leftOut: {
      notes: [...seed.projects.map(notDeclared), ...refused],
      templates: [...seed.projects, ...seed.templates],
    },
  };
}

/** The seed's prefix for a script it takes (`seedNodeTest`'s notes). */
const SEEDED = "seeded nodeTest project";

function notDeclared(project: NodeTestSeed["projects"][number]): string {
  const dir = project.cwd ?? "";
  const script =
    dir !== "" && project.name.startsWith(`${dir}:`)
      ? project.name.slice(dir.length + 1)
      : project.name;
  const where = dir === "" ? "package.json" : `${dir}/package.json`;
  return `script "${script}" in ${where} runs node --test, and ${POLICY_FILE} declares no node:test project; add its nodeTest entry from the template below`;
}

/** What `squeal init` would seed; nothing when a manifest cannot be read, as init then reports. */
function seeded(root: string): NodeTestSeed {
  try {
    return seedNodeTest(root);
  } catch {
    return { projects: [], notes: [], templates: [] };
  }
}

export function readRunners(
  facts: RepoFacts,
  nodeTest: ReturnType<typeof nodeTestProjects>,
  pytest: readonly PytestRunner[],
  jest: JestRunners = { projects: [], notes: [], paths: [] },
): Runners {
  return {
    vitest: vitestDetected(facts.root),
    vitestBelowRoot: vitestBelowRoot(facts.root, facts.manifests),
    vitestProjects: facts.testFiles.projects ?? [],
    nodeTest: nodeTest.projects.map((p) => ({
      name: p.name,
      cwd: p.cwd ?? "",
      include: p.include,
      // Row 005-150: empty ones stay out, so a plan without them reads as before.
      ...(p.argv.length > 0 ? { argv: p.argv } : {}),
      ...(p.exclude !== undefined && p.exclude.length > 0 ? { exclude: p.exclude } : {}),
      source: p.source,
    })),
    nodeTestLeftOut: nodeTest.leftOut,
    pytest,
    pytestOverlaps: pytestOverlaps(facts, pytest),
    jest: jest.projects,
    jestNotes: jest.notes,
  };
}

/** Each pair of pytest projects that select some of the same tracked test files, with the fix. */
function pytestOverlaps(facts: RepoFacts, pytest: readonly PytestRunner[]): PytestOverlap[] {
  const files = pytest.map((p) => new Set(projectFiles(facts, p)));
  const overlaps: PytestOverlap[] = [];
  pytest.forEach((a, i) => {
    for (let j = i + 1; j < pytest.length; j++) {
      const b = pytest[j] as PytestRunner;
      const shared = [...(files[i] as Set<string>)].filter((f) => files[j]?.has(f)).length;
      if (shared > 0) {
        const fix = overlapFix(a, b, files[i] as Set<string>, files[j] as Set<string>);
        overlaps.push({ projects: [a.name, b.name], testFiles: shared, fix });
      }
    }
  });
  return overlaps;
}

/**
 * The project whose `cwd` holds the other's excludes that directory, when the
 * other selects every file it selects there (review 0.1.263 B1: else the
 * exclude would drop files no project runs); else a project gives the shared
 * files up, the wider one when one `cwd` holds the other.
 */
function overlapFix(
  a: PytestRunner,
  b: PytestRunner,
  aFiles: ReadonlySet<string>,
  bFiles: ReadonlySet<string>,
): string {
  const wide = a.cwd === b.cwd ? null : under(b.cwd, a.cwd) ? a : under(a.cwd, b.cwd) ? b : null;
  const narrow = wide === a ? b : a;
  const [wideFiles, narrowFiles] = wide === a ? [aFiles, bFiles] : [bFiles, aFiles];
  const covered =
    wide !== null && [...wideFiles].every((f) => !under(f, narrow.cwd) || narrowFiles.has(f));
  if (wide === null || !covered) {
    return `keep each test file in one project: narrow the include of pytest project "${(wide ?? b).name}" or add the shared files to its exclude`;
  }
  return `add "${posix.relative(wide.cwd, narrow.cwd)}/**" to the exclude of pytest project "${wide.name}"`;
}

/** Whether `dir` is `parent` or lies under it; `""` is the root. */
function under(dir: string, parent: string): boolean {
  return parent === "" || dir === parent || dir.startsWith(`${parent}/`);
}

/**
 * D3 step 2: one run per project and test file, as the daemon runs them.
 * From the store when a daemon listed them; else Vitest's files when 003 D7
 * detects it, each listed project's tracked files and the files Jest
 * selected (`jestPaths`, review Wave 41 B1: runs are summed per project,
 * paths counted once across every runner).
 */
export function warmupOf(
  facts: RepoFacts,
  runners: Runners,
  projects: readonly Pick<NodeTestProject, "cwd" | "include" | "exclude">[],
  jestPaths: readonly string[] = [],
  containers: readonly ContainerProject[] = [],
): Warmup {
  const { testFiles } = facts;
  if (testFiles.source === "store") {
    const runs = testFiles.runs ?? testFiles.paths.length;
    return {
      source: "store",
      testFiles: runs,
      paths: testFiles.paths.length,
      withoutCurrentResult: Math.max(0, runs - (testFiles.current ?? 0)),
      ...unlistedContainers(facts, testFiles.paths, containers),
    };
  }
  // Row 005-149: Vitest's listing counts one run per project and file; a read of its config, per path.
  const vitestRuns = runners.vitest ? (testFiles.runs ?? testFiles.paths.length) : 0;
  const nodeTest = projects.map((p) => projectFiles(facts, p));
  // Row 005-152: each Jest project's files as Jest selected them; a project not read counts none.
  const jest = (runners.jest ?? []).reduce((sum, p) => sum + (p.testFiles ?? 0), 0);
  const runs = nodeTest.reduce((sum, files) => sum + files.length, vitestRuns + jest);
  const paths = new Set([
    ...(runners.vitest ? testFiles.paths : []),
    ...nodeTest.flat(),
    ...jestPaths,
  ]).size;
  return {
    source: testFiles.source,
    testFiles: runs,
    paths,
    withoutCurrentResult: runs,
  };
}

/** A configured node:test or pytest project that runs in container target `container`. */
export type ContainerProject = Pick<NodeTestProject, "cwd" | "include" | "exclude"> & {
  readonly container: string;
};

/**
 * Row 005-156: the tracked files of container projects the daemon's listing
 * lacks, while their targets are not allowed or not listed yet (spec 027
 * D4.2), each counted once, with those targets sorted; nothing when none.
 */
function unlistedContainers(
  facts: RepoFacts,
  listed: readonly string[],
  containers: readonly ContainerProject[],
): Pick<Warmup, "unlistedContainerFiles" | "unlistedContainers"> {
  const known = new Set(listed);
  const files = new Set<string>();
  const targets = new Set<string>();
  for (const project of containers) {
    const own = projectFiles(facts, project);
    // A project whose container already listed any of its files is listed, not blocked.
    if (own.length === 0 || own.some((file) => known.has(file))) continue;
    for (const file of own) files.add(file);
    targets.add(project.container);
  }
  if (files.size === 0) return {};
  return { unlistedContainerFiles: files.size, unlistedContainers: [...targets].sort() };
}

/**
 * Row 005-152: each declared `containers` target and whether this machine's
 * `containers.json` allows it (spec 027 D4), with that file's path, `~` for
 * the home folder. A file read only: Docker is never started.
 */
export function planContainers(
  root: AbsolutePath,
  policy: Policy,
  env: Readonly<Record<string, string | undefined>>,
): { readonly containers: readonly PlanContainer[]; readonly consentPath: string } {
  const settings = loadContainerConsent(env as NodeJS.ProcessEnv);
  const names = Object.keys(policy.containers).sort();
  const found =
    names.length === 0 ? null : containerConsentFor(settings, root, resolveCommonDir(root) ?? root);
  const containers = names.map((name) => {
    const target = policy.containers[name];
    return {
      name,
      image: target?.image ?? "",
      ...(target?.network === undefined ? {} : { network: target.network }),
      consented: isTargetConsented(found?.consent, name),
    };
  });
  const home = env.HOME !== undefined && env.HOME !== "" ? env.HOME : homedir();
  const path = settings.path;
  const consentPath = path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path;
  return { containers, consentPath };
}
