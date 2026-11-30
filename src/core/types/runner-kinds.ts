import type { Policy } from "./policy.js";

/*
 * Card 10 (`specifications/011-core/research/runner-kinds.md`): the one table
 * of what each runner kind is, as data, and three readers. Imports types only
 * and makes no call at module level, so a bundle that does not read it drops it.
 */

/** A runner kind. Its id is its lane, composite member name, host and remote runner name. */
export type RunnerKind = "vitest" | "node-test" | "pytest" | "jest";

/** A kind whose projects squeal.config.json lists; Vitest's come from its own config. */
export type ListedKind = Exclude<RunnerKind, "vitest">;

/** The kind's squeal.config.json key: the project list of a listed kind. */
export type ConfigKey = "vitest" | "nodeTest" | "pytest" | "jest";

export interface RunnerKindFacts {
  readonly key: ConfigKey;
  /** Whether a check group may name it as `runner` (Jest may not). */
  readonly grouped: boolean;
  /** Its name in Squeal's texts. */
  readonly name: string;
  /** Whether it runs single tests of a file; a test pins it to its traits' `focuses`. */
  readonly focuses: boolean;
}

export const RUNNER_KINDS = {
  vitest: { key: "vitest", grouped: true, name: "Vitest", focuses: true },
  "node-test": { key: "nodeTest", grouped: true, name: "node:test", focuses: false },
  pytest: { key: "pytest", grouped: true, name: "pytest", focuses: true },
  jest: { key: "jest", grouped: false, name: "Jest", focuses: false },
} as const satisfies Record<RunnerKind, RunnerKindFacts>;

export const KINDS = ["vitest", "node-test", "pytest", "jest"] as const;

/** The listed runners' project lists from `Policy`, or a partial slice with `jest` optional. */
export interface ProjectLists {
  readonly nodeTest: readonly { readonly name: string }[];
  readonly pytest: readonly { readonly name: string }[];
  readonly jest?: readonly { readonly name: string }[];
}

/** The listed kind whose list names `project`, else Vitest (names are unique, 003 D7). */
export function kindOfProject(policy: ProjectLists, project: string): RunnerKind {
  for (const kind of KINDS) {
    if (kind === "vitest") continue;
    if (policy[RUNNER_KINDS[kind].key]?.some((p) => p.name === project)) return kind;
  }
  return "vitest";
}

/** The listed kinds with at least one project, in `KINDS` order. Never Vitest: ask `runsVitest`. */
export function listedKinds(policy: ProjectLists): ListedKind[] {
  const kinds: ListedKind[] = [];
  for (const kind of KINDS) {
    if (kind === "vitest") continue;
    if ((policy[RUNNER_KINDS[kind].key]?.length ?? 0) > 0) kinds.push(kind);
  }
  return kinds;
}

/** One project entry of a listed kind `K` in `Policy`. */
export type ListedProject<K extends ListedKind = ListedKind> =
  Policy[(typeof RUNNER_KINDS)[K]["key"]][number];

/** The projects `kind` lists in `policy`. */
export function projectsOf<K extends ListedKind>(
  policy: Policy,
  kind: K,
): readonly ListedProject<K>[] {
  return policy[RUNNER_KINDS[kind].key] as readonly ListedProject<K>[];
}
