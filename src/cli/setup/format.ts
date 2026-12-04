import { vitestBelowRootReason } from "../../core/daemon/runner.js";
import { plural } from "../../core/text.js";
import { ANTIGRAVITY_DISABLED } from "../antigravity/install.js";
import { codexRuntimeLine } from "./codex-runtime.js";
import { excludeKeys } from "./exclude.js";
import type { HarnessFact } from "./harnesses.js";
import type { LintFact } from "./lint.js";
import type { CodexTrust, PlanCheck, Runners, SetupPlan, Warmup } from "./plan.js";

/** The plan for a human: one section per D3 step 2 fact, then what is outdated. */
export function formatPlan(plan: SetupPlan): string {
  const lines = [`Squeal setup plan for ${plan.root}`, "", "Harnesses:"];
  for (const h of plan.harnesses) lines.push(...harnessLines(h));
  lines.push(
    "",
    ...runnerLines(plan.runners),
    ...checksLines(plan.checks ?? []),
    ...lintLines(plan.lint),
    ...containerLines(plan),
  );
  const config = plan.config;
  lines.push(
    `Config: ${config.path} ${
      config.exists
        ? config.tracked
          ? "exists, tracked by git"
          : "exists, not tracked by git: commit it"
        : config.elsewhere === null
          ? "is missing"
          : `is missing here; one is in ${config.elsewhere}`
    }`,
    ...config.problems.map((p) => `  problem: ${p}`),
  );

  lines.push("", "Instruction files:");
  if (plan.instructions.length === 0) lines.push("  none");
  for (const file of plan.instructions) {
    const aliases = file.aliases.length === 0 ? "" : ` (also ${file.aliases.join(", ")})`;
    const block =
      file.block.state === "absent"
        ? "no Squeal block"
        : file.block.state === "unterminated"
          ? `a Squeal block begins at line ${file.block.line} with no end: fix it by hand`
          : `Squeal block v${file.block.version} at line ${file.block.line}, ${file.block.state}`;
    lines.push(
      `  ${file.path}${aliases}: read by ${file.harnesses.join(" and ")}; ${file.exists ? block : "does not exist"}`,
    );
    const squeal = plan.squealMentions.find((m) => m.file === file.path);
    if (squeal !== undefined) {
      lines.push(
        `    Squeal already named outside the block, line ${squeal.line}: ${squeal.text.trim()}`,
      );
    }
  }

  lines.push("", "Gate lines:");
  if (plan.gates.length === 0) lines.push("  none");
  for (const gate of plan.gates) {
    lines.push(`  ${gate.id}: ${gate.text.trim()}`);
    lines.push(
      gate.proposed === null
        ? `    ${gate.reason}: reword it by hand`
        : `    reworded: ${gate.proposed.trim()}`,
    );
  }
  if (plan.mentions.length > 0) {
    lines.push("  The test command where it is no gate (not offered as edits):");
    for (const m of plan.mentions) lines.push(`    ${m.file}:${m.line}: ${m.text.trim()}`);
  }

  lines.push("", ...slowLines(plan.slow));
  // 004 D7 (task 004-81): suites Squeal does not cover; none excluded, no section.
  const excluded = plan.excluded?.vitest ?? [];
  if (excluded.length > 0) {
    lines.push("", "Not covered, excluded by squeal.config.json:");
    for (const glob of excluded) lines.push(`  Vitest test files matching ${JSON.stringify(glob)}`);
  }

  lines.push(
    "",
    `Codex trust: ${trustText(plan.codexTrust)}`,
    ...codexRuntimeLine(plan.codexRuntime),
    warmupLine(plan.warmup),
    "",
  );
  if (plan.outdated.length === 0) lines.push("Nothing is outdated.");
  else lines.push("Outdated:", ...plan.outdated.map((line) => `  ${line}`));
  return `${lines.join("\n")}\n`;
}

/** D3 "Slow tests and build-output tests": each group, its evidence and its default. */
function slowLines(slow: SetupPlan["slow"]): string[] {
  const lines = ["Slow groups:"];
  if (slow.groups.length === 0) lines.push("  none found");
  for (const group of slow.groups) {
    // Row 005-70: an exclude candidate's default is its runners' `exclude`, never slow.
    const exclude = group.declaredSlow ? null : (group.exclude ?? null);
    // Row 005-161: setup's suggested answer, not Squeal's runtime default; `--slow none` declines it.
    const slowDefault = group.defaultSlow
      ? "setup suggests slow; --slow none keeps it unmarked"
      : "setup suggests not slow";
    // Row 005-147: a partial exclude is offered, not taken by default; the group keeps the slow default.
    const byDefault =
      exclude === null
        ? slowDefault
        : exclude.kept.length === 0
          ? `default excluded (${excludeKeys(exclude)})`
          : `${slowDefault}; ${exclude.globs.join(", ")} name${exclude.globs.length === 1 ? "s" : ""} a build output, offered for ${excludeKeys(exclude)}, default kept`;
    lines.push(
      `  ${group.dir} (${group.files.length} files): ${group.reasons.join("; ")}`,
      ...(group.buildOutputs ?? []).map(
        (o) =>
          `    tests build output ${o.path}${o.exists ? "" : " (not built here)"}: ${o.evidence.map((e) => e.detail).join("; ")}`,
      ),
      `    ${group.declaredSlow ? "declared slow" : `not declared slow; ${byDefault}`}; inputs: ${group.declaredInputs.join(", ") || "none"}`,
    );
  }
  for (const script of slow.unresolvedScripts) {
    lines.push(`  not resolved statically: ${script}`);
  }
  return lines;
}

/** One harness: where it stands, then why its plugin does not run or how to install it. */
function harnessLines(h: HarnessFact): string[] {
  const plugin =
    h.plugin === null ? "plugin not installed" : `plugin ${h.plugin.version} (${h.plugin.scope})`;
  return [
    `  ${h.id}: ${h.onPath ? "on the PATH" : "not on the PATH"}, ${plugin}`,
    // Spec 024 D6: Antigravity runs no hook of a plugin its config.json disables.
    ...(h.plugin?.disabled === true ? [`    disabled: ${ANTIGRAVITY_DISABLED}`] : []),
    ...(h.onPath && h.plugin === null ? h.installCommands.map((c) => `    install: ${c}`) : []),
  ];
}

/** The runners found, each seeded project's notes, then what the config leaves out or runs twice. */
function runnerLines(runners: Runners): string[] {
  const seeds =
    (by: string) => (p: { name: string; source: "config" | "seed"; testFiles?: number }) => {
      // Row 005-152: a project Jest selects no file for says so, as `infra-core`'s empty config.
      const notes = [
        ...(p.testFiles === 0 ? ["0 test files"] : []),
        ...(p.source === "seed" ? [`squeal ${by} would seed it`] : []),
      ];
      return `${p.name}${notes.length === 0 ? "" : ` (${notes.join("; ")})`}`;
    };
  const pytest = runners.pytest ?? [];
  const jest = runners.jest ?? [];
  const found = [
    ...(runners.vitest ? [vitestText(runners.vitestProjects ?? [])] : []),
    ...runners.nodeTest.map((p) => `node:test ${seeds("init")(p)}`),
    ...pytest.map((p) => `pytest ${seeds("setup")(p)}`),
    ...jest.map((p) => `Jest ${seeds("setup")(p)}`),
  ];
  return [
    `Runners: ${found.join(", ") || "none found"}`,
    ...[...pytest, ...jest].flatMap((p) => p.notes.map((n) => `  note: ${n}`)),
    ...(runners.jestNotes ?? []).map((n) => `  note: ${n}`),
    ...gapLines(runners),
  ];
}

/** Row 005-147: Vitest, with the projects it listed files of. */
function vitestText(projects: readonly string[]): string {
  return projects.length === 0 ? "Vitest" : `Vitest (projects ${projects.join(", ")})`;
}

/** Row 005-147: the policy's `checks` groups, each with its kind and moment; none, no line. */
function checksLines(checks: readonly PlanCheck[]): string[] {
  if (checks.length === 0) return [];
  return [`Checks: ${checks.map((c) => `${c.name} (${c.kind}, at ${c.at})`).join(", ")}`];
}

/** The config files the lint line names per tool; `--plan --json` has them all. */
const SHOWN_CONFIGS = 3;

/** Row 005-147: whether lint runs, its tools, and what the worktree installed or configures. */
function lintLines(lint: LintFact | undefined): string[] {
  if (lint === undefined) return [];
  const found = lint.detected.map((d) => {
    const shown = d.configFiles.slice(0, SHOWN_CONFIGS);
    const more = d.configFiles.length - shown.length;
    const configs =
      shown.length === 0
        ? ""
        : `, config ${shown.join(", ")}${more === 0 ? "" : `, and ${more} more`}`;
    // Row 005-150: an installed linter with no config file says so.
    const installed = configs === "" ? "installed (no config)" : "installed";
    return `${d.tool} ${d.installed ? installed : "not installed"}${configs}`;
  });
  // Row 005-152: the configured tools installed run; the others are named not installed below.
  const installed = lint.configuredTools.filter(
    (tool) => lint.detected.find((d) => d.tool === tool)?.installed === true,
  );
  const tools = installed.length > 0 ? installed : lint.configuredTools;
  const state = lint.enabled ? `on for ${tools.join(", ") || "no tool"}` : "off";
  return [`Lint: ${state}; ${found.join("; ")}`];
}

/** Row 005-152: each declared container target and whether this machine allows it; none, no line. */
function containerLines(plan: SetupPlan): string[] {
  const containers = plan.containers ?? [];
  if (containers.length === 0) return [];
  const where = plan.containerConsentPath ?? "containers.json";
  const text = containers.map(
    (c) => `${c.name} (image ${c.image}, ${c.consented ? "allowed" : `not allowed in ${where}`})`,
  );
  return [`Containers: ${text.join(", ")}`];
}

/**
 * Rows 005-79 and 005-80 (D3 step 2 as amended 2026-10-22): what the config
 * leaves out or runs twice, each with its fix. None makes `--check` exit 1.
 */
function gapLines(runners: Runners): string[] {
  const below = runners.vitestBelowRoot ?? [];
  const leftOut = runners.nodeTestLeftOut ?? { notes: [], templates: [] };
  return [
    ...(below.length === 0
      ? []
      : [`  not run: Vitest in ${below.join(", ")}: ${vitestBelowRootReason(below)}`]),
    ...leftOut.notes.map((note) => `  not run: ${note}`),
    ...(leftOut.templates.length === 0
      ? []
      : [
          "    nodeTest entries to complete by hand:",
          ...JSON.stringify(leftOut.templates, null, 2)
            .split("\n")
            .map((line) => `    ${line}`),
        ]),
    ...(runners.pytestOverlaps ?? []).map(
      ({ projects: [a, b], testFiles, fix }) =>
        `  run twice: ${testFiles} test file${testFiles === 1 ? "" : "s"} that pytest projects "${a}" and "${b}" both select; to run each once, ${fix}`,
    ),
  ];
}

/** Row 005-80: the runs a warm-up makes, one per project and file, and the paths when fewer. */
function warmupLine(warmup: Warmup): string {
  const paths =
    warmup.paths === undefined || warmup.paths === warmup.testFiles
      ? ""
      : `, one run per project and file (${warmup.paths} paths)`;
  // Row 005-147: Vitest's own listing counts the files; only no current result is a guess then.
  const estimated =
    warmup.source === "store"
      ? ""
      : warmup.source === "vitest"
        ? " (listed by Vitest; no daemon has run them here)"
        : " (estimated: no daemon has listed them)";
  // Row 005-156: container projects' files the daemon has not listed are not among them.
  const targets = warmup.unlistedContainers ?? [];
  const unlisted =
    (warmup.unlistedContainerFiles ?? 0) > 0
      ? `; plus ${plural(warmup.unlistedContainerFiles ?? 0, "test file")} in unlisted container ${targets.length === 1 ? "target" : "targets"} (${targets.join(", ")})`
      : "";
  return `Warm-up: runs all ${warmup.testFiles} test files${paths}, ${warmup.withoutCurrentResult} without a current result${estimated}${unlisted}`;
}

function trustText(trust: CodexTrust): string {
  switch (trust.state) {
    case "not-checked":
      return `not checked; ${trust.command} checks it`;
    case "trusted":
      return `all ${trust.hooks} hooks of the plugin trusted`;
    case "untrusted":
      return `${trust.untrusted} of ${trust.hooks} hooks of the plugin not trusted; ${trust.command} has Codex trust them`;
    case "unavailable":
      return `not read (${trust.reason}); ${trust.command} checks it`;
  }
}
