import { existsSync } from "node:fs";
import { join } from "node:path";
import { loadPolicy, POLICY_FILE } from "../../core/daemon/policy.js";
import { isRecord } from "../../core/fs/json.js";
import type { AbsolutePath } from "../../core/types/common.js";
import { type CodexHookTrust, readCodexTrust } from "../codex/trust.js";
import { containerProjects } from "../container-blocked.js";
import type { SeededProject } from "../node-test-seed.js";
import { PLUGIN_ID } from "../plugin-id.js";
import { BLOCK_VERSION, instructionFiles } from "./block.js";
import type { BuildOutputCandidate } from "./build-outputs.js";
import { slowCandidates } from "./candidates.js";
import { type CodexRuntimeFact, codexRuntimeOutdated, readCodexRuntime } from "./codex-runtime.js";
import { scanGates, squealLine } from "./gates.js";
import { type HarnessFact, type HarnessId, readHarnesses } from "./harnesses.js";
import { type JestRunner, jestRunners } from "./jest.js";
import { detectLint, type LintFact } from "./lint.js";
import { type PytestRunner, pytestRunners } from "./pytest.js";
import { otherWorktrees, readJson, readRepoFacts } from "./repo.js";
import { nodeTestProjects, planContainers, readRunners, warmupOf } from "./runners.js";
import { testFileUniverse, unselected } from "./test-globs.js";

/*
 * `squeal setup --plan [--json]`, spec 005 D3 step 2: read-only facts of one
 * worktree, and what `--check` calls outdated. The JSON is the interface the
 * setup skill reads (D3, "The skill"), so it is versioned (styleguide).
 */

export const SETUP_PLAN_SCHEMA_VERSION = 1;

export interface SetupPlan {
  readonly schemaVersion: typeof SETUP_PLAN_SCHEMA_VERSION;
  readonly root: AbsolutePath;
  readonly harnesses: readonly HarnessFact[];
  readonly runners: Runners;
  readonly config: ConfigFact;
  /** The instruction file each harness reads (D4), one entry per file they resolve to. */
  readonly instructions: readonly InstructionFile[];
  /** Each instruction file's first line naming Squeal outside the managed block (row 005-47). */
  readonly squealMentions: readonly Mention[];
  /** Gate lines of committed instruction files (D5). */
  readonly gates: readonly GateLine[];
  /** The test command where it is no gate: other files, negated or naming Squeal (D5, 005-47). */
  readonly mentions: readonly Mention[];
  readonly slow: SlowFacts;
  /**
   * Policy `vitest.exclude` (004 D7 as amended 2026-10-18, task 004-81):
   * Vitest test-file globs Squeal does not cover. Absent from older plans.
   */
  readonly excluded?: { readonly vitest: readonly string[] };
  readonly codexTrust: CodexTrust;
  /**
   * Row 002-34 (spec 002 D7): the fixed Codex plugin's runtime, ready when a
   * new session finds a complete one. Absent from older plans.
   */
  readonly codexRuntime?: CodexRuntimeFact;
  readonly warmup: Warmup;
  /**
   * Row 005-147 (D3 as amended 2026-12-04): the policy's `lint` keys beside
   * the linters the worktree installed or configures. Absent from older plans.
   */
  readonly lint?: LintFact;
  /** Row 005-147: the policy's `checks` groups (spec 019 D1). Absent from older plans. */
  readonly checks?: readonly PlanCheck[];
  /**
   * Row 005-152: the policy's `containers` targets (spec 027 D4), sorted by
   * name, each with this machine's consent. Informational: no target makes
   * `--check` exit 1. Absent from older plans.
   */
  readonly containers?: readonly PlanContainer[];
  /** Row 005-152: the consent file `containers` reads, `~` for the home folder. Absent from older plans. */
  readonly containerConsentPath?: string;
  /** One line per finding that makes `--check` exit 1. */
  readonly outdated: readonly string[];
}

export interface Runners {
  /** Vitest as 003 D7 detects it, as the daemon does (`vitestDetected`, row 005-79). */
  readonly vitest: boolean;
  /**
   * Row 005-79 (003 D7 as amended 2026-10-22): directories below the root
   * whose `package.json` lists `vitest` while `vitest` is false. Squeal loads
   * Vitest from the root only and runs none of their tests. Absent from older plans.
   */
  readonly vitestBelowRoot?: readonly string[];
  /**
   * Row 005-147: the Vitest project names Vitest listed files of (`vitest
   * list`, row 005-145), sorted; empty when it did not list or has none.
   * Absent from older plans.
   */
  readonly vitestProjects?: readonly string[];
  /** `config` when `squeal.config.json` declares `nodeTest`; else what `squeal init` would seed. */
  readonly nodeTest: readonly {
    readonly name: string;
    readonly cwd: string;
    readonly include: readonly string[];
    /** Row 005-150: the flags before `--test`; absent when there are none. */
    readonly argv?: readonly string[];
    /** Row 005-150: the project's exclude globs; absent when there are none. */
    readonly exclude?: readonly string[];
    readonly source: "config" | "seed";
  }[];
  /** Row 005-80: the `node --test` scripts the config leaves out. Absent from older plans. */
  readonly nodeTestLeftOut?: NodeTestLeftOut;
  /** Spec 007 D1: `config` when `squeal.config.json` lists `pytest` projects; else what setup would seed. */
  readonly pytest?: readonly PytestRunner[];
  /** Row 005-80: each pair of `pytest` projects that select the same test files. Absent from older plans. */
  readonly pytestOverlaps?: readonly PytestOverlap[];
  /** Spec 028 D1.2: `config` when `squeal.config.json` lists `jest` projects; else what setup would seed. */
  readonly jest?: readonly JestRunner[];
  /** Spec 028 D1.2: the seed's notes on Jest configs it does not seed itself. Absent from older plans. */
  readonly jestNotes?: readonly string[];
}

/** Row 005-152: one declared container target and whether this machine allows Squeal to run it. */
export interface PlanContainer {
  readonly name: string;
  /** The local image Squeal inspects, never builds or pulls. */
  readonly image: string;
  /** The declared network, `{composeProject}` unfilled; absent for Docker's default. */
  readonly network?: string;
  /** Whether `containers.json` allows this target for this repository. */
  readonly consented: boolean;
}

/** One `checks` group (spec 019 D1) as the plan names it. */
export interface PlanCheck {
  readonly name: string;
  /** When the group runs on its own (019 D1 `at`). */
  readonly at: string;
  readonly kind: "tests" | "lint";
}

/**
 * While the config declares no node:test project, each `package.json`
 * script that runs `node --test` (003 D1): empty once it declares one.
 */
export interface NodeTestLeftOut {
  /** The seed's note on each refused script, and one per script it would take. */
  readonly notes: readonly string[];
  /** The `nodeTest` entry for each, as `squeal init` prints it: a refused one's to complete by hand. */
  readonly templates: readonly SeededProject[];
}

/** Two pytest projects that both select some test files: each runs them, once per project. */
export interface PytestOverlap {
  readonly projects: readonly [string, string];
  /** How many tracked test files both select. */
  readonly testFiles: number;
  /** How to run each once, as one clause. */
  readonly fix: string;
}

export interface ConfigFact {
  readonly path: typeof POLICY_FILE;
  readonly exists: boolean;
  readonly tracked: boolean;
  /** Another worktree's config, the main checkout's first, when this worktree has none. */
  readonly elsewhere: string | null;
  /** What `loadPolicy` reports: unknown keys, wrong types, unreadable JSON. */
  readonly problems: readonly string[];
  /** Keys specs 002 to 005 added that the repository's evidence calls for and the file lacks. */
  readonly missingKeys: readonly ("nodeTest" | "slow" | "pytest" | "jest" | "vitest.exclude")[];
}

export interface InstructionFile {
  /** Worktree-relative, as a harness reads it. */
  readonly path: string;
  /** Other paths that resolve to the same file (D4: one block per file). */
  readonly aliases: readonly string[];
  readonly harnesses: readonly HarnessFact["id"][];
  readonly exists: boolean;
  readonly tracked: boolean;
  readonly block: BlockState;
}

/** D4: the managed block in a file. */
export type BlockState =
  | { readonly state: "absent" }
  | { readonly state: "current" | "outdated"; readonly version: number; readonly line: number }
  | { readonly state: "unterminated"; readonly line: number };

export interface GateLine {
  /** `<file>:<line>`, as `squeal init --gate <id>=<reword|keep>` takes it. */
  readonly id: string;
  readonly file: string;
  readonly line: number;
  readonly text: string;
  /** The test command the line runs, as written. */
  readonly command: string;
  /** `null` when the line cannot be reworded in place; `reason` says why. */
  readonly proposed: string | null;
  /** Why `proposed` is `null`: inside a code block, or more than the test command runs. */
  readonly reason: string | null;
}

export interface Mention {
  readonly file: string;
  readonly line: number;
  readonly text: string;
}

export interface SlowFacts {
  readonly groups: readonly SlowGroup[];
  /** Candidate npm scripts no static rule resolves to test files (`<dir>:<name> = <text>`). */
  readonly unresolvedScripts: readonly string[];
}

/** D3 "Slow tests and build-output tests": test files of one directory, one question. */
export interface SlowGroup {
  readonly dir: string;
  readonly files: readonly string[];
  /** Why each file is a candidate, deduplicated. */
  readonly reasons: readonly string[];
  /** The question's default: `false` for a node:test project no other rule agrees on. */
  readonly defaultSlow: boolean;
  /** `slow.include` (or a `slow` node:test project) already holds some of the files. */
  readonly declaredSlow: boolean;
  /** The `inputs` globs that apply to the group's files. */
  readonly declaredInputs: readonly string[];
  /**
   * Row 005-70: the build outputs the group's tests name, gitignored or
   * written by a build script, each with its evidence. Absent from older plans.
   */
  readonly buildOutputs?: readonly BuildOutputCandidate[];
  /** Row 005-70: where the group goes when excluded; `null` without build-output evidence. */
  readonly exclude?: ExcludeProposal | null;
}

/**
 * D3 step 4: each runner's `exclude` an excluded group is written to. Wave 13
 * B1: the globs select only test files that name a build output, so a yes by
 * default never drops a source test.
 */
export interface ExcludeProposal {
  /**
   * Worktree-relative, as `squeal setup --exclude` takes them: the group's
   * `<dir>/**` when every test file it selects names a build output,
   * descendants included; else each of the group's files that names one.
   */
  readonly globs: readonly string[];
  /** Each glob's targets; a node:test project's glob is relative to its `cwd`, as its `exclude` takes it. */
  readonly into: readonly (
    | { readonly runner: "vitest"; readonly glob: string }
    | { readonly runner: "nodeTest"; readonly project: string; readonly glob: string }
  )[];
  /** The group's files no glob selects: they name no build output and stay slow candidates. */
  readonly kept: readonly string[];
}

/**
 * Spec 005 D3: Codex trust of the plugin's hooks, read through `codex
 * app-server` only when `PlanOptions.codexTrust` asks and Codex is on the
 * PATH with the plugin; `command` applies it.
 */
export type CodexTrust = (
  | { readonly state: "not-checked" }
  | Exclude<CodexHookTrust, { readonly state: "unavailable" }>
  | { readonly state: "unavailable"; readonly reason: string }
) & { readonly command: string };

export interface Warmup {
  /** `store` when a daemon listed the test files, `vitest` when Vitest did (row 005-145); else counted from the tracked files. */
  readonly source: "store" | "vitest" | "config-text" | "default";
  /** One per project and test file, as the daemon runs them (row 005-80). */
  readonly testFiles: number;
  /** The distinct test-file paths among them (row 005-80). Absent from older plans. */
  readonly paths?: number;
  /** Of `testFiles`, those a warm-up would run: without a current result here. Never negative. */
  readonly withoutCurrentResult: number;
  /**
   * Row 005-156: with `source` `store`, the tracked files of container projects
   * the daemon has not listed (their target not allowed or not listed yet,
   * spec 027 D4.2), not in `testFiles`. Absent when there is none.
   */
  readonly unlistedContainerFiles?: number;
  /** Row 005-156: the container targets of those files, sorted. Absent with them. */
  readonly unlistedContainers?: readonly string[];
}

export interface PlanOptions {
  readonly env: Readonly<Record<string, string | undefined>>;
  /** Read Codex trust through `codex app-server` (`readCodexTrust`); default not checked. */
  readonly codexTrust?: boolean;
  /** Harnesses explicitly selected via `--harness` (review 0.1.603 B1); included even when undetected. */
  readonly requestedHarnesses?: readonly HarnessId[];
}

const TRUST_COMMAND = "squeal init --harness codex --trust";

export async function buildPlan(root: AbsolutePath, options: PlanOptions): Promise<SetupPlan> {
  return (await readPlan(root, options)).plan;
}

/** The plan and the test files a `--slow` or `--input` test glob must select (row 005-40). */
export async function readPlan(
  root: AbsolutePath,
  options: PlanOptions,
): Promise<{ readonly plan: SetupPlan; readonly testFiles: readonly string[] }> {
  const facts = await readRepoFacts(root);
  const { policy, problems } = loadPolicy(root);
  const raw = readJson(join(root, POLICY_FILE));
  const nodeTest = nodeTestProjects(facts, policy, raw);
  const { projects } = nodeTest;
  const pytest = pytestRunners(facts, policy, raw, options.env);
  const jest = await jestRunners(facts, policy, raw, options.env);
  const runners = readRunners(facts, nodeTest, pytest, jest);
  const exists = existsSync(join(root, POLICY_FILE));
  const slow = await slowCandidates(facts, policy, runners);
  const config: ConfigFact = {
    path: POLICY_FILE,
    exists,
    tracked: facts.tracked.includes(POLICY_FILE),
    elsewhere: exists ? null : await configElsewhere(root),
    problems,
    missingKeys: [
      ...(exists && runners.nodeTest.some((p) => p.source === "seed") ? ["nodeTest" as const] : []),
      // Row 005-70: an exclude candidate's default is the runner's `exclude`, not `slow`;
      // B1: the files it keeps are still slow candidates.
      ...(exists &&
      !(isRecord(raw) && "slow" in raw) &&
      slow.groups.some((g) => g.defaultSlow && (g.exclude?.kept.length ?? 1) > 0)
        ? ["slow" as const]
        : []),
      ...(exists ? seededKeys(raw, runners) : []),
      // Row 005-70: an exclude candidate for Vitest not kept slow, and no `vitest.exclude`;
      // row 005-147: only a whole group, the one setup excludes by default.
      ...(exists &&
      !(isRecord(raw) && isRecord(raw.vitest) && "exclude" in raw.vitest) &&
      slow.groups.some(
        (g) =>
          !g.declaredSlow &&
          g.exclude?.kept.length === 0 &&
          g.exclude.into.some((i) => i.runner === "vitest"),
      )
        ? ["vitest.exclude" as const]
        : []),
    ],
  };
  const harnesses = readHarnesses(root, options.env, options.requestedHarnesses);
  const instructions = instructionFiles(
    root,
    facts.tracked,
    harnesses.map((h) => h.id),
  );
  const { gates, mentions } = scanGates(root, facts.tracked, {
    nodeTest: runners.nodeTest.length > 0,
  });
  const universe = testFileUniverse(facts, [...projects, ...pytest], jest.paths);
  const codexRuntime = readCodexRuntime(options.env);
  const containers = planContainers(root, policy, options.env);
  const plan: SetupPlan = {
    schemaVersion: SETUP_PLAN_SCHEMA_VERSION,
    root,
    harnesses,
    runners,
    config,
    instructions,
    squealMentions: instructions.flatMap((f) => squealLine(root, f.path) ?? []),
    gates,
    mentions,
    slow,
    excluded: { vitest: policy.vitest.exclude },
    codexTrust: await codexTrust(root, harnesses, options),
    codexRuntime,
    warmup: warmupOf(
      facts,
      runners,
      [...projects, ...pytest],
      jest.paths,
      containerProjects(policy).map((c) => c.project),
    ),
    lint: detectLint(root, facts.tracked, policy),
    checks: policy.checks.map((group) => ({
      name: group.name,
      at: group.at,
      kind: "lint" in group ? ("lint" as const) : ("tests" as const),
    })),
    containers: containers.containers,
    containerConsentPath: containers.consentPath,
    outdated: [
      ...outdated(config, instructions),
      ...unselected(policy, universe),
      ...codexRuntimeOutdated(codexRuntime),
    ],
  };
  return { plan, testFiles: universe };
}

/**
 * Spec 007 D1 and 028 D1.2: the key of each runner setup would seed, when
 * the config lacks it; init's default `pytest: []` is seeded over, not reported.
 */
function seededKeys(raw: unknown, runners: Runners): ("pytest" | "jest")[] {
  const absent = (key: string) => !(isRecord(raw) && key in raw);
  const seeds = (list: readonly { readonly source: string }[] = []) =>
    list.some((p) => p.source === "seed");
  return [
    ...(absent("pytest") && seeds(runners.pytest) ? ["pytest" as const] : []),
    ...(absent("jest") && seeds(runners.jest) ? ["jest" as const] : []),
  ];
}

async function codexTrust(
  root: AbsolutePath,
  harnesses: readonly HarnessFact[],
  options: PlanOptions,
): Promise<CodexTrust> {
  const codex = harnesses.find((h) => h.id === "codex");
  if (options.codexTrust !== true || codex?.onPath !== true || codex.plugin === null) {
    return { state: "not-checked", command: TRUST_COMMAND };
  }
  return { ...(await readCodexTrust(root, options.env, PLUGIN_ID)), command: TRUST_COMMAND };
}

async function configElsewhere(root: AbsolutePath): Promise<string | null> {
  for (const other of await otherWorktrees(root)) {
    if (existsSync(join(other, POLICY_FILE))) return join(other, POLICY_FILE);
  }
  return null;
}

function outdated(config: ConfigFact, instructions: readonly InstructionFile[]): string[] {
  const lines: string[] = [];
  // An unusable config is something to fix, like an outdated one (review 005-13 S1).
  for (const problem of config.problems) lines.push(`${POLICY_FILE}: ${problem}`);
  if (!config.exists) {
    lines.push(
      config.elsewhere === null
        ? `${POLICY_FILE} is missing: worktrees run on defaults`
        : `${POLICY_FILE} is only in ${config.elsewhere}: this worktree runs on defaults`,
    );
  } else if (!config.tracked) {
    lines.push(`${POLICY_FILE} is not tracked by git: other worktrees run on defaults`);
  }
  for (const key of config.missingKeys) lines.push(`${POLICY_FILE} has no "${key}" key`);
  for (const { path, block } of instructions) {
    if (block.state === "outdated") {
      lines.push(`${path}: the Squeal block is v${block.version}, older than v${BLOCK_VERSION}`);
    } else if (block.state === "unterminated") {
      lines.push(`${path}:${block.line}: a Squeal block begins with no end; fix it by hand`);
    }
  }
  return lines;
}
