import { coverageOn } from "../core/code/coverage/runtime.js";
import { IMPLICIT_LINT_GROUP } from "../core/daemon/check-groups.js";
import { lintGroupOf } from "../core/lint/pass/moment.js";
import type { CheckMoment, ResolvedGroup } from "../core/types/check-groups.js";
import type { Policy } from "../core/types/policy.js";
import { type ConfigKey, KINDS, RUNNER_KINDS } from "../core/types/runner-kinds.js";
import { TESTS_GROUP } from "../core/types/scheduler.js";
import {
  type ChecksConfig,
  introLine,
  NO_CONFIG_PROBLEMS,
  problemsBlock,
} from "./checks-config.js";

/*
 * Row 005-126: `squeal checks`' text. One block per check, in config order,
 * then the default checks: a name line, then one fact per line. Spec 019's
 * "group" is a check here; `squeal run <group>` is unchanged.
 */

/** What the store says of one test check: its listed files and their last results. */
export interface CheckResults {
  /** The test files the check owns in the daemon's last listing. */
  readonly files: number;
  readonly pass: number;
  readonly fail: number;
  /** Pending, stale, not run or unknown at the revision. */
  readonly notCurrent: number;
}

/** What the store gives `checksText`; `null` when there is no store or it cannot be read. */
export interface StoreView {
  /** The worktree's latest revision; `null` before the first. */
  readonly revision: number | null;
  /** Each test check's results by its name; absent for a lint check. */
  readonly results: ReadonlyMap<string, CheckResults>;
}

/**
 * Row 005-153: what the worktree and this machine have beside the policy.
 * Absent facts keep the policy-only text.
 */
export interface MachineFacts {
  /** The configured lint tools installed in the worktree (`detectLint`). */
  readonly installedLint?: ReadonlySet<string>;
  /** The declared container targets, by whether this machine allows them. */
  readonly containers?: ContainerReadiness;
}

export interface ContainerReadiness {
  readonly allowed: readonly string[];
  readonly notAllowed: readonly string[];
  /** The user's `containers.json`. */
  readonly settingsPath: string;
  /**
   * Row 005-156: the container projects with no listed file: their target is
   * not allowed, or, with a store, the daemon's listing holds none of their
   * files. Absent when there is none.
   */
  readonly unlistedProjects?: readonly string[];
}

/**
 * When a check runs, and who starts it, for each moment but `manual`
 * (`runs`): spec 019 D6's words for the moment.
 */
const WHEN: Readonly<Record<Exclude<CheckMoment, "manual">, string>> = {
  edit: "after each edit",
  pause: "between your turns: Squeal starts it when your turn ends, not after an edit",
  stop: "at Stop: Squeal starts it when you stop, and Stop waits for it, not after an edit",
  commit: "when you commit: Squeal starts it when it sees a new commit, not after an edit",
};

function runnerName(key: ConfigKey): string {
  for (const kind of KINDS) {
    if (RUNNER_KINDS[kind].key === key) return RUNNER_KINDS[kind].name;
  }
  return key;
}

/**
 * Every block of `squeal checks` for `groups` (`resolveGroups`' order) under
 * `policy`, with `store`'s counts when there is one; `command` names the CLI;
 * `config`, what squeal.config.json gave that Squeal could not use (row 005-164).
 */
export function checksText(
  policy: Policy,
  groups: readonly ResolvedGroup[],
  store: StoreView | null,
  command: string,
  notCovered: string,
  facts: MachineFacts = {},
  config: ChecksConfig = NO_CONFIG_PROBLEMS,
): string {
  const unlisted = unlistedOwners(groups, policy, facts.containers?.unlistedProjects ?? []);
  const blocks = groups.flatMap((group) => {
    const owned = unlisted.get(group.name) ?? [];
    // Row 005-158 (review wave 42 B2): a default group owning unlisted container projects stays shown.
    const shown = group.index !== null || owned.length > 0 || defaultShown(group, policy, store);
    return shown ? [groupBlock(group, policy, store, command, facts, owned)] : [];
  });
  const lint = defaultLintBlock(policy, command, facts);
  if (lint !== null) blocks.push(lint);
  const containers =
    facts.containers === undefined ? null : containersLine(facts.containers, command);
  if (containers !== null) blocks.push(`${containers}\n`);
  // Row 005-164: what the config could not give comes before the checks it did.
  const problems = problemsBlock(config, command);
  if (problems !== null) blocks.unshift(problems);
  const intro = introLine(config, policy.checks.length);
  const fact = gateFact(policy, command);
  const tail = fact === null ? notCovered : `${fact}\n\n${notCovered}`;
  return `${intro}\n\n${blocks.join("\n")}\n${tail}\n`;
}

/**
 * Spec 020 D21 (row 020-78): with coverage or complexity off, the quality gate
 * reads no stored results and runs every test file it selects on the machine it
 * is started on. `null` when both are on (`coverageOn`).
 */
function gateFact(policy: Policy, command: string): string | null {
  if (coverageOn(policy)) return null;
  const reason = !policy.coverage.enabled
    ? "coverage is off (coverage.enabled in squeal.config.json)"
    : "complexity is off (complexity.enabled in squeal.config.json)";
  return `Quality gate (\`${command} code --base <ref>\`): ${reason}, so the gate reads no stored results and runs every test file it selects on the machine it is started on.`;
}

/**
 * A default check is shown while it can hold a file: `tests` unless the
 * store's listing has none left that no other check selects, `slow` only
 * where the config marks files slow.
 */
function defaultShown(group: ResolvedGroup, policy: Policy, store: StoreView | null): boolean {
  if (group.select.kind !== "marked") return false;
  if (group.name !== TESTS_GROUP) return marks(group.select);
  const files = store?.results.get(group.name)?.files;
  return policy.checks.length === 0 || files === undefined || files > 0;
}

function marks(select: Extract<ResolvedGroup["select"], { kind: "marked" }>): boolean {
  return select.include.length > 0 || select.projects.length > 0;
}

function groupBlock(
  group: ResolvedGroup,
  policy: Policy,
  store: StoreView | null,
  command: string,
  facts: MachineFacts,
  unlisted: readonly string[],
): string {
  const results = store?.results.get(group.name);
  const off = never(group, policy);
  // Row 005-156: container projects whose files the count cannot hold yet.
  const excluding =
    unlisted.length === 0 ? "" : ` (excluding unlisted container projects: ${unlisted.join(", ")})`;
  const lines = [
    group.name,
    ...(group.description === undefined ? [] : [`  Description: ${group.description}`]),
    `  Selects: ${selects(group, policy, facts)}`,
    ...(results === undefined ? [] : [`  Test files now: ${results.files}${excluding}`]),
    `  Runs: ${off === null ? runs(group, command) : `never: ${off}`}`,
    ...(group.after.length === 0 ? [] : [`  Starts after: ${group.after.join(", ")}`]),
    ...(off === null ? [`  Run it now: \`${command} run ${group.name} --wait 60000\``] : []),
    ...(prePr(group) ? [`  Before a pull request: ${prePrText(group.name, command)}`] : []),
    ...(results === undefined || results.files === 0
      ? []
      : [`  Last result${revisionText(store)}: ${resultText(results)}`]),
  ];
  return `${lines.join("\n")}\n`;
}

/**
 * Row 005-156: the unlisted container `projects` each test check would own,
 * by check name. A check of their runner owns them, of their project or of
 * every one; one marked slow, when it names the project. In `groups`' order
 * a check that owns a whole project ends the search, as the first check
 * that selects a file owns it (`groupView`); `tests` owns what no check
 * above it owns whole.
 */
function unlistedOwners(
  groups: readonly ResolvedGroup[],
  policy: Policy,
  projects: readonly string[],
): ReadonlyMap<string, readonly string[]> {
  const owners = new Map<string, string[]>();
  for (const name of projects) {
    const runner = policy.pytest.some((p) => p.name === name) ? "pytest" : "nodeTest";
    for (const group of groups) {
      const owns = ownership(group, runner, name);
      if (owns === "none") continue;
      owners.set(group.name, [...(owners.get(group.name) ?? []), name]);
      if (owns === "whole") break;
    }
  }
  return owners;
}

function ownership(
  group: ResolvedGroup,
  runner: ConfigKey,
  project: string,
): "whole" | "part" | "none" {
  const { select } = group;
  if (select.kind === "lint") return "none";
  if (select.kind === "tests") {
    if (select.runner !== runner || (select.project !== null && select.project !== project)) {
      return "none";
    }
    return select.tests === null ? "whole" : "part";
  }
  if (!select.slow) return "whole";
  return select.projects.some((p) => p.runner === runner && p.name === project) ? "whole" : "none";
}

/**
 * Review of cand/0.1.565, B1: the tools of lint check `group` the lint pass
 * runs, by the pass's own ownership rule (`lintGroupOf`, the first check
 * that selects a tool of `lint.tools`).
 */
function ownedTools(group: ResolvedGroup, policy: Policy): readonly string[] {
  return policy.lint.tools.filter((tool) => lintGroupOf(policy, tool)?.name === group.name);
}

/**
 * Why the lint pass never runs lint check `group`, or `null` when it does:
 * lint is off (the pass lints nothing, `lint/pass/index.ts`), `lint.tools` is
 * empty (review 0.1.565-r2 N1, row 005-130), or a check above it owns each of
 * its tools. A test check always runs.
 */
function never(group: ResolvedGroup, policy: Policy): string | null {
  if (group.select.kind !== "lint") return null;
  if (!policy.lint.enabled) return "lint is off (lint.enabled in squeal.config.json)";
  if (policy.lint.tools.length === 0) return "lint.tools is empty (squeal.config.json)";
  return ownedTools(group, policy).length === 0 ? "a check above it owns each of its tools" : null;
}

function selects(group: ResolvedGroup, policy: Policy, facts: MachineFacts): string {
  const { select } = group;
  switch (select.kind) {
    case "tests": {
      const project = select.project === null ? "" : ` of project "${select.project}"`;
      const tests = select.tests === null ? "" : ` matching ${select.tests.join(", ")}`;
      return `${runnerName(select.runner)} test files${project}${tests}`;
    }
    case "lint": {
      const owned = ownedTools(group, policy);
      if (owned.length > 0) return lintWith(owned, facts);
      return select.tools === null
        ? "lint, every tool in lint.tools"
        : `lint with ${select.tools.join(" and ")}`;
    }
    case "marked": {
      const named = [
        ...(select.include.length === 0 ? [] : [`slow.include ${select.include.join(", ")}`]),
        ...select.projects.map(({ runner, name }) => `${runnerName(runner)} entry "${name}"`),
      ].join("; ");
      if (select.slow) return `test files marked slow: ${named}`;
      return `the test files no other check selects${marks(select) ? ", except those marked slow" : ""}`;
    }
  }
}

/** When the check runs and who starts it; Stop's wait when it waits for a check of another moment. */
function runs(group: ResolvedGroup, command: string): string {
  if (group.at === "manual") {
    return `only on request: Squeal does not start it; \`${command} run ${group.name} --wait 60000\` does`;
  }
  const when = WHEN[group.at];
  return group.stopRequires && group.at !== "stop" ? `${when}; Stop waits for it` : when;
}

/** Spec 026 D4.5 (row 026-07): a test check only on request has a narrow pre-PR run. */
function prePr(group: ResolvedGroup): boolean {
  return group.at === "manual" && group.select.kind !== "lint";
}

function prePrText(name: string, command: string): string {
  return `\`${command} run ${name} --base <ref> --wait\` runs only the test files your changes since <ref> select; the check's other files wait for \`${command} run ${name}\` or CI`;
}

function revisionText(store: StoreView | null): string {
  return store?.revision === null || store === null ? "" : ` at revision ${store.revision}`;
}

function resultText({ pass, fail, notCurrent }: CheckResults): string {
  const parts = [
    ...(pass === 0 ? [] : [`${pass} pass`]),
    ...(fail === 0 ? [] : [`${fail} ${fail === 1 ? "fails" : "fail"}`]),
    ...(notCurrent === 0 ? [] : [`${notCurrent} not current`]),
  ];
  return parts.join(", ");
}

/**
 * Lint as the config enables it for the tools no lint check owns (019 D2):
 * the edited file at each edit (spec 017 D5), with no run command of its
 * own. Ownership is the lint pass's own (`lintGroupOf`); with every tool
 * owned, no block (review of cand/0.1.565).
 */
function defaultLintBlock(policy: Policy, command: string, facts: MachineFacts): string | null {
  if (!policy.lint.enabled) return null;
  const tools = policy.lint.tools.filter((tool) => lintGroupOf(policy, tool) === null);
  if (tools.length === 0) return null;
  // Row 017-40: `run lint` runs these tools unless a declared group takes the name.
  const named = policy.checks.some((group) => group.name === IMPLICIT_LINT_GROUP);
  return [
    "lint",
    `  Selects: ${lintWith(tools, facts)}`,
    "  Runs: after each edit, on the edited file",
    ...(named ? [] : [`  Run it now: \`${command} run lint --wait 60000\``]),
    `  Findings: \`${command} lint\``,
    "",
  ].join("\n");
}

/**
 * Row 005-153: `tools` the lint pass runs. Once the worktree installed one of
 * them, only the installed ones, then the others as not installed; with none
 * installed (no `node_modules` yet) or no install facts, every one.
 */
function lintWith(tools: readonly string[], facts: MachineFacts): string {
  const installed = tools.filter((tool) => facts.installedLint?.has(tool) === true);
  if (installed.length === 0 || installed.length === tools.length) {
    return `lint with ${tools.join(" and ")}`;
  }
  const missing = tools.filter((tool) => !installed.includes(tool));
  return `lint with ${installed.join(" and ")} (${missing.join(", ")} not installed)`;
}

/**
 * Row 005-153: the declared container targets this machine has not allowed,
 * whose projects' files stay unknown, then those it allows. `null` with none.
 */
function containersLine(
  { allowed, notAllowed, settingsPath }: ContainerReadiness,
  command: string,
): string | null {
  const parts = [
    ...(notAllowed.length === 0
      ? []
      : [
          `${notAllowed.join(", ")} not allowed in ${settingsPath}; their projects' test files stay unknown until \`${command} setup ${notAllowed.map((name) => `--allow-container ${name}`).join(" ")}\` allows them and their images exist locally.`,
        ]),
    ...(allowed.length === 0
      ? []
      : [
          `${allowed.join(", ")} allowed; Squeal never builds or pulls ${allowed.length === 1 ? "its image" : "their images"}.`,
        ]),
  ];
  return parts.length === 0 ? null : `Containers: ${parts.join(" ")}`;
}
