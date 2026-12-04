import { homedir } from "node:os";
import { posix } from "node:path";
import { consentFor } from "../core/daemon/container-guard.js";
import { createInputMatcher } from "../core/keys/glob.js";
import { containerConsentPath } from "../core/runner-host/container/consent.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { Policy } from "../core/types/policy.js";
import { RUNNER_KINDS } from "../core/types/runner-kinds.js";

/*
 * Row 005-156: a configured `pytest` or `nodeTest` project that runs in a
 * container target lists no file while its target is not allowed or not
 * listed yet (spec 027 D4.2, `createContainerGuardRunner`). The CLI then
 * names that project for one of its files, instead of calling it a file no
 * runner lists. File reads only: the policy and `containers.json`; Docker
 * never starts.
 */

/** The container project a file belongs to, and whether this machine allows its target. */
export interface BlockedContainer {
  readonly runner: "pytest" | "node-test";
  readonly project: string;
  readonly target: string;
  /** Whether `containers.json` allows `target` for this repository. */
  readonly allowed: boolean;
  /** The consent file, `~` for the home folder. */
  readonly settingsPath: string;
}

/** A project with the keys that place a file in it. */
export interface PathProject {
  readonly cwd?: string;
  readonly include: readonly string[];
  readonly exclude?: readonly string[];
}

/**
 * Whether `project` selects `rel`, a root-relative path: its `include`
 * minus its `exclude`, both relative to its `cwd`, as the adapters match
 * them (`retry-unlisted.ts`).
 */
export function projectSelects(project: PathProject, rel: string): boolean {
  const from = posix.relative(project.cwd ?? "", rel);
  // Outside the project only when the first segment is exactly `..`: `..x.test.ts` is inside.
  if (from === ".." || from.startsWith("../")) return false;
  return (
    createInputMatcher(project.include)(from) && !createInputMatcher(project.exclude ?? [])(from)
  );
}

/** The configured container projects, node:test first, then pytest, in config order. */
export function containerProjects(policy: Policy): {
  readonly runner: BlockedContainer["runner"];
  readonly project: PathProject & { readonly name: string; readonly container: string };
}[] {
  const listed = [
    ...policy.nodeTest.map((project) => ({ runner: "node-test" as const, project })),
    ...policy.pytest.map((project) => ({ runner: "pytest" as const, project })),
  ];
  return listed.flatMap(({ runner, project }) => {
    const { container } = project;
    return container === undefined ? [] : [{ runner, project: { ...project, container } }];
  });
}

/**
 * The container project that selects `rel`, with this machine's consent
 * for its target; `null` when no container project selects it.
 */
export function blockedContainerForPath(
  root: AbsolutePath,
  rel: string,
  policy: Policy,
  env: NodeJS.ProcessEnv = process.env,
): BlockedContainer | null {
  const found = containerProjects(policy).find(({ project }) => projectSelects(project, rel));
  if (found === undefined) return null;
  const target = found.project.container;
  return {
    runner: found.runner,
    project: found.project.name,
    target,
    allowed: consentFor(root, target, env) !== null,
    settingsPath: shownConsentPath(env),
  };
}

/** `containers.json`'s path with the home folder as `~`, as `squeal setup` shows it. */
export function shownConsentPath(env: NodeJS.ProcessEnv = process.env): string {
  const path = containerConsentPath(env);
  const home = env.HOME !== undefined && env.HOME !== "" ? env.HOME : homedir();
  return path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path;
}

/** Why a file of a container project has no result: its target not allowed, or not listed yet. */
export function blockedContainerNote(info: BlockedContainer, command = "squeal"): string {
  const runnerName = RUNNER_KINDS[info.runner].name;
  const where = `belongs to ${runnerName} project "${info.project}" in container target "${info.target}"`;
  return info.allowed
    ? `${where}, whose test files are not listed yet (check \`${command} status\` or \`${command} checks\`)`
    : `${where} (not allowed in ${info.settingsPath}); its files stay unknown until \`${command} setup --allow-container ${info.target}\` allows it and its image exists locally`;
}
