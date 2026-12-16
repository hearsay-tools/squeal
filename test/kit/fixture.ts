import type { Policy } from "../../src/core/types/policy.js";
import type { CancelCause } from "../../src/core/types/runner.js";
import type { Pack } from "./driver.js";
import {
  isTest,
  type Module,
  type Outcome,
  type Scenario,
  type Step,
  type Written,
} from "./scenarios/types.js";

type Files = Readonly<Record<string, string>>;
export interface Setup {
  files?: Files;
  links?: Files;
  policy?: Partial<Policy>;
}

export interface Write {
  path: string;
  text: string;
  beside: Files;
  remove: string[];
}

export const TIMEOUT_MS = 120_000;
export const MARKER_WAIT_MS = 60_000;

interface Test {
  name: string;
  path: string;
  fullName: string;
}

type Action =
  | { kind: "open" | "restart" | "switch" }
  | { kind: "holds" | "lacks"; path: string; of: Test[] }
  | {
      kind: "edit";
      write: Write;
      added: boolean;
      sameStat: boolean;
      reaches: Test[];
      direct: Test[];
    }
  | {
      kind: "run";
      expect: (Test & { outcome: Outcome })[];
      cut: { marker: string; cause: CancelCause; waitMs: number } | null;
    };
export type Operation = { at: number; tree: string } & Action;

/** Render the bytes and ordered operations once. Every checkout starts from the same files. */
export function render(scenario: Scenario, pack: Pack) {
  const modules = new Map(Object.entries(scenario.modules));
  function of(name: string): Module {
    const module = modules.get(name);
    if (module === undefined) throw new Error(`${scenario.name} has no module ${name}`);
    return module;
  }
  const pathOf = (name: string) => pack.path(name, of(name));
  function test(name: string): Test {
    const m = of(name);
    if (!isTest(m)) throw new Error(`${name} is no test module`);
    return { name, path: pathOf(name), fullName: pack.fullName(m.check) };
  }
  const tests = [...modules].filter(([, m]) => isTest(m)).map(([name]) => test(name));
  const hooks = [...modules].filter(([, m]) => m.kind === "hook").map(([name]) => pathOf(name));
  const { files: config, links = {}, policy = {} } = pack.setup?.({ hooks }) ?? {};
  const files = { ...pack.project, ...config };
  const initial = new Map<string, Files>();
  function write(besides: Map<string, Files>, name: string, module: Written): Write {
    const beside = pack.beside?.(name, module) ?? {};
    const remove = Object.keys(besides.get(name) ?? {}).filter((path) => !(path in beside));
    besides.set(name, beside);
    return { path: pathOf(name), text: pack.text(module, of), beside, remove };
  }
  for (const [name, m] of modules) {
    if (m.kind === "absent") continue;
    const w = write(initial, name, m);
    files[w.path] = w.text;
    Object.assign(files, w.beside);
  }
  let tree = "a";
  let current = new Map(initial);
  const trees = new Map([[tree, current]]);
  function action(step: Step): Action {
    if ("worktree" in step) {
      tree = step.worktree;
      const existing = trees.get(tree);
      current = existing ?? new Map(initial);
      trees.set(tree, current);
      return { kind: existing ? "switch" : "open" };
    }
    if ("restart" in step) return { kind: "restart" };
    if ("edit" in step)
      return {
        kind: "edit",
        added: !current.has(step.edit),
        write: write(current, step.edit, step.to),
        sameStat: step.sameStat === true,
        reaches: step.reaches.map(test),
        direct: (step.direct ?? []).map(test),
      };
    if ("run" in step) {
      let cut = null;
      if (step.cut !== undefined) {
        const held = of(step.cut);
        if (held.kind !== "held") throw new Error(`${step.cut} is no held module`);
        cut = {
          marker: `${held.holds}.started`,
          cause: pack.cut ?? "stop",
          waitMs: MARKER_WAIT_MS,
        };
      }
      return {
        kind: "run",
        cut,
        expect: Object.entries(step.expect).map(([name, outcome]) => ({ ...test(name), outcome })),
      };
    }
    const ofTests = step.of.map(test);
    return "lacks" in step
      ? { kind: "lacks", path: pathOf(step.lacks), of: ofTests }
      : { kind: "holds", path: pathOf(step.holds), of: ofTests };
  }
  const steps: Operation[] = [{ at: -1, tree, kind: "open" }];
  for (const [at, step] of scenario.steps.entries()) {
    const op = action(step);
    steps.push({ at, tree, ...op });
  }
  return {
    files,
    links,
    hooks,
    tests,
    steps,
    policy: {
      ...policy,
      observe: { runtimeInputs: true },
      coverage: { enabled: false },
      lint: { enabled: false },
      runner: { timeoutMs: TIMEOUT_MS },
    },
  };
}
