import { mkdirSync, realpathSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { CancelCause, RunnerAdapter } from "../../src/core/types/runner.js";
import { Assertions } from "./assertions.js";
import { FixtureFiles } from "./files.js";
import { render, type Setup } from "./fixture.js";
import type { Module, Scenario, Written } from "./scenarios/types.js";
import { playStep } from "./steps.js";
import type { Gap, Played } from "./verdicts.js";
import type { OpenWorktree } from "./worktrees.js";

/*
 * Spec 016 D1: the kit's driver. It writes a scenario's fixture with a
 * pack, then drives the pack's adapter through `RunnerAdapter` alone: list,
 * run, edit, `invalidate` or `recheck`, `affected`, `closure`, run again,
 * and cut a run with its signals. It starts no daemon. A play's worktrees
 * share one scratch store, and what each run observed reaches it by the
 * path its runner takes today (`worktrees.ts`), so it checks outcomes and
 * reach, in a second worktree and after a restart too; transitions are the
 * core's. It names no runner: everything a runner knows is its pack.
 */

/** What the pack opens over, beyond the files it wrote. */
export interface Fixture {
  /** The paths of the scenario's `hook` modules: the runner loads each before every test file. */
  readonly hooks: readonly string[];
}

/** What a runner gives to join the kit (spec 016 D1). */
export interface Pack {
  readonly name: string;
  /**
   * Where module `name` lives: from the fixture root, or an absolute path
   * outside the worktree, which a revision never names.
   */
  readonly path: (name: string, module: Module) => string;
  /** The module's text in the runner's language; `of` is any module of the scenario by name. */
  readonly text: (module: Written, of: (name: string) => Module) => string;
  /**
   * Files written beside module `name` each time it is written, by path as
   * `path` gives one, such as an install's metadata; a later write removes
   * those it no longer lists.
   */
  readonly beside?: (name: string, module: Written) => Readonly<Record<string, string>>;
  /** The full name of check `check` as the runner reports it. */
  readonly fullName: (check: string) => string;
  /** The project's own files, by path from the fixture root. */
  readonly project: Readonly<Record<string, string>>;
  /** Hook-dependent project files, ignored links and project configuration. */
  readonly setup?: (fixture: Fixture) => Setup;
  /**
   * Opens the adapter over the written fixture; `scratch` is the
   * worktree's own directory outside it, kept across a restart.
   */
  readonly open: (
    root: AbsolutePath,
    scratch: AbsolutePath,
    fixture: Fixture,
  ) => Promise<RunnerAdapter>;
  /**
   * The cause the driver cuts a held run for. Default `stop`, which every
   * adapter honours; under another an adapter may run to the end
   * (`RunOptions.signal`).
   */
  readonly cut?: CancelCause;
  /** Scenarios the runner is documented not to meet, by scenario name. */
  readonly known?: Readonly<Record<string, Gap>>;
  /**
   * Per-runner forms of some scenarios, each played besides the pack's own
   * form: where runner knowledge lives (spec 016 D1).
   */
  readonly variants?: readonly Variant[];
}

/** A per-runner form of some scenarios (spec 016 D1). */
export interface Variant {
  /** What it changes, as a test's title reads it, such as `--require`. */
  readonly name: string;
  /** The scenarios it plays, by name. */
  readonly scenarios: readonly string[];
  /** The pack they play through: the runner's pack with the variant's forms, and its own `known`. */
  readonly pack: Pack;
}

/** One way a kit file plays a scenario: through the pack, or through one of its variants. */
export interface Form {
  readonly scenario: Scenario;
  /** The variant's name; absent for the pack's own form. */
  readonly variant: string | undefined;
  readonly pack: Pack;
}

/** Every scenario through `pack`, each followed by the variants that play it. */
export function forms(scenarios: readonly Scenario[], pack: Pack): Form[] {
  return scenarios.flatMap((scenario) => [
    { scenario, variant: undefined, pack },
    ...(pack.variants ?? [])
      .filter((variant) => variant.scenarios.includes(scenario.name))
      .map((variant) => ({ scenario, variant: variant.name, pack: variant.pack })),
  ]);
}

const errorText = (error: unknown) =>
  error instanceof Error ? (error.stack ?? error.message) : String(error);

/** One worktree of a play: its files, and while open its adapter, keys and store connection. */
interface Tree {
  listed: readonly TestFileRef[];
  /** Its directory outside the files, the pack's `scratch`. */
  readonly home: AbsolutePath;
  readonly files: FixtureFiles;
  opened: OpenWorktree | null;
}

/**
 * Plays `scenario` through `pack` in a fresh directory under `scratch`:
 * worktree `a`, and each worktree a step names, all over one store.
 */
export async function play(scenario: Scenario, pack: Pack, scratch: string): Promise<Played> {
  const { initRepository, OpenWorktree } = await import("./worktrees.js");
  const dir = join(scratch, `${scenario.name}-${pack.name.replace(/\W+/g, "-")}`);
  mkdirSync(join(dir, "common"), { recursive: true });
  const common = realpathSync(join(dir, "common")) as AbsolutePath;
  const fixture = render(scenario, pack);
  const score = new Assertions(fixture.tests);
  const trees = new Map<string, Tree>();
  /** Writes worktree `name`: the pack's project files and the scenario's modules, as first written. */
  const plant = (name: string): Tree => {
    mkdirSync(join(dir, name, "worktree"), { recursive: true });
    const files = new FixtureFiles(realpathSync(join(dir, name, "worktree")));
    for (const [path, text] of Object.entries(fixture.files)) files.put(path, text);
    for (const [path, target] of Object.entries(fixture.links)) {
      mkdirSync(dirname(files.at(path)), { recursive: true });
      symlinkSync(target, files.at(path));
    }
    initRepository(files.root);
    const home = realpathSync(join(dir, name)) as AbsolutePath;
    const tree: Tree = { listed: [], home, files, opened: null };
    trees.set(name, tree);
    return tree;
  };

  try {
    for (const op of fixture.steps) {
      const { at, tree: name, kind } = op;
      const tree = trees.get(name) ?? plant(name);
      if (kind === "open" || kind === "restart") {
        const closing = tree.opened;
        tree.opened = null;
        await closing?.close();
        const root = tree.files.root as AbsolutePath;
        tree.opened = await OpenWorktree.open(name, root, common, () =>
          pack.open(root, tree.home, fixture),
        );
        tree.listed = await tree.opened.adapter.testFiles();
        const listed = tree.listed.map((file) => file.path);
        score.score(op, { at, tree: name, kind, listed });
      } else if (kind === "switch") score.score(op, { at, tree: name, kind });
      else {
        if (!tree.opened) throw new Error(`worktree ${name} is not open`);
        const facts = await playStep(
          {
            opened: tree.opened,
            listed: tree.listed,
            files: tree.files,
            dir,
            tests: fixture.tests,
            note: (text) => score.note(text),
          },
          op,
        );
        score.score(op, facts);
      }
    }
  } catch (error) {
    score.error(`threw: ${errorText(error)}`);
  } finally {
    for (const tree of trees.values()) {
      try {
        await tree.opened?.close();
      } catch (error) {
        score.error(`close threw: ${errorText(error)}`);
      }
      tree.files.cleanup();
    }
  }
  return score.played(scenario.name, pack.name, pack.known?.[scenario.name]);
}
