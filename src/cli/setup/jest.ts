import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { POLICY_FILE } from "../../core/daemon/policy.js";
import { compare } from "../../core/fs/compare.js";
import { isRecord } from "../../core/fs/json.js";
import type { AbsolutePath } from "../../core/types/common.js";
import type { Policy } from "../../core/types/policy.js";
import { jestTestFiles, seedJest } from "../jest-seed.js";
import type { SetupPlan } from "./plan.js";
import type { RepoFacts } from "./repo.js";

/*
 * Spec 028 D1.2 on 005 D3: the plan lists the Jest projects the config
 * declares, or else those setup would seed, and applying the choices writes
 * the seeded ones into `squeal.config.json`, as `pytest.ts` does for pytest.
 */

/** One Jest project of the plan, with the seed's notes. */
export interface JestRunner {
  readonly name: string;
  /** Worktree-relative: the Jest config file, or a `package.json` with a `jest` key. */
  readonly config: string;
  /** The inline project of `config`'s `projects` (`JestProject.project`); absent, `config` itself. */
  readonly project?: string;
  /** Worktree-relative folder Jest runs from, `""` for the root. */
  readonly cwd: string;
  readonly source: "config" | "seed";
  /** The seed's notes on this project: no Jest installed yet, a config that failed to read. */
  readonly notes: readonly string[];
  /**
   * Row 005-152: the test files Jest selects for it, as the daemon lists
   * them; absent when its config was not read (no Jest installed, a failed read).
   */
  readonly testFiles?: number;
}

/** The Jest projects of the plan, and the seed's notes on configs it did not seed. */
export interface JestRunners {
  readonly projects: readonly JestRunner[];
  /** A skipped catch-all root config, an expanded `projects` list. Empty for declared projects. */
  readonly notes: readonly string[];
  /**
   * Review Wave 41 B1: the distinct test files the read projects select,
   * worktree-relative and sorted, for the warm-up's paths and the test
   * globs `--check` validates; kept out of the plan's JSON.
   */
  readonly paths: readonly string[];
}

/**
 * The declared Jest projects when the config has a `jest` list, an empty one
 * an opt-out, as for `pytest`; else what setup would seed.
 */
export async function jestRunners(
  facts: RepoFacts,
  policy: Policy,
  raw: unknown,
  env: Readonly<Record<string, string | undefined>> = process.env,
): Promise<JestRunners> {
  if (declaresJest(raw)) {
    const files = await jestTestFiles(facts.root, policy.jest, env).catch(() => []);
    return {
      paths: union(files),
      projects: policy.jest.map((p, i) => {
        const listed = files[i];
        return {
          name: p.name,
          config: p.config,
          ...(p.project === undefined ? {} : { project: p.project }),
          cwd: p.cwd ?? dirOf(p.config),
          source: "config",
          notes: [],
          ...(listed == null ? {} : { testFiles: listed.length }),
        };
      }),
      notes: [],
    };
  }
  const taken = new Set([...policy.nodeTest, ...policy.pytest].map((p) => p.name));
  let seed: Awaited<ReturnType<typeof seedJest>>;
  try {
    seed = await seedJest(facts.root, facts.tracked, env, taken);
  } catch {
    return { projects: [], notes: [], paths: [] };
  }
  const own = (name: string) => (note: string) => note.startsWith(`jest project "${name}"`);
  return {
    projects: seed.projects.map((p) => ({
      name: p.name,
      config: p.config,
      ...(p.project === undefined ? {} : { project: p.project }),
      cwd: p.cwd ?? dirOf(p.config),
      source: "seed",
      notes: seed.notes.filter(own(p.name)),
      ...(p.files === undefined ? {} : { testFiles: p.files.length }),
    })),
    paths: union(seed.projects.map((p) => p.files)),
    notes: seed.notes.filter(
      (n) => !n.startsWith("seeded jest project") && !seed.projects.some((p) => own(p.name)(n)),
    ),
  };
}

/** The distinct paths of `lists`, sorted; a list not read adds none. */
function union(lists: readonly (readonly string[] | null | undefined)[]): string[] {
  return [...new Set(lists.flatMap((list) => list ?? []))].sort(compare);
}

/**
 * Whether the config declares its `jest` projects: any list, an empty one
 * included, is the user's answer and is never seeded over (005 D3 as amended
 * 2026-12-04).
 */
export function declaresJest(raw: unknown): boolean {
  return isRecord(raw) && Array.isArray(raw.jest);
}

/** Whether the config's `jest` key lists a project: a write never replaces one. */
function listsJest(raw: unknown): boolean {
  return isRecord(raw) && Array.isArray(raw.jest) && raw.jest.length > 0;
}

/**
 * Writes the plan's seeded Jest projects as `jest` in the config, keeping
 * every other key, when it still lists none; the lines say what changed.
 * Throws only on a failed write.
 */
export function writeJestSeed(root: AbsolutePath, plan: SetupPlan): string[] {
  const seeded = (plan.runners.jest ?? []).filter((p) => p.source === "seed");
  if (seeded.length === 0) return [];
  const path = join(root, POLICY_FILE);
  let text = "";
  let config: Record<string, unknown> = {};
  try {
    text = readFileSync(path, "utf8");
    const value: unknown = JSON.parse(text);
    if (!isRecord(value)) return [];
    config = value;
  } catch {
    if (text !== "") return [];
  }
  // The plan seeds only when it read no `jest` list; an empty one here is the
  // default an older `squeal init` wrote while applying, not an opt-out.
  if (listsJest(config)) return [];
  config.jest = seeded.map(({ name, config: file, project, cwd }) => ({
    name,
    config: file,
    ...(project === undefined ? {} : { project }),
    ...(cwd === dirOf(file) ? {} : { cwd }),
  }));
  const indent = /^([ \t]+)"/m.exec(text)?.[1] ?? 2;
  writeFileSync(path, `${JSON.stringify(config, null, indent)}\n`);
  return [
    ...seeded.map((p) => `seeded jest project "${p.name}" in ${POLICY_FILE}`),
    ...seeded.flatMap((p) => p.notes),
  ];
}

/** A worktree-relative file's folder, `""` at the root. */
function dirOf(file: string): string {
  const dir = dirname(file);
  return dir === "." ? "" : dir;
}
