import { createRecoveringRunner } from "../../src/core/daemon/runner.js";
import type {
  InvalidatedPath,
  RunnerAdapter,
  RunnerEnvironment,
  RunReport,
} from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";

/*
 * Row 026-109: adapters a recovering runner makes, over two projects whose
 * environment a test moves while none is live. `unit.config.ts` in a batch
 * recreates `unit`, as a config file's project is (spec 021 D20.3).
 */

export const IDLE = 8 * 60_000;
export const CONFIG = "unit.config.ts";
export const edit: InvalidatedPath[] = [{ path: "src/a.ts", kind: "change" }];
export const REPORT: RunReport = {
  end: "completed",
  durationMs: 1,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure: null,
};

/** A test's hold on the next `create`, released by `release()`. */
export interface Gate {
  wait: Promise<void>;
  release: () => void;
}

export function gate(): Gate {
  let release = () => {};
  const wait = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { wait, release };
}

export function fakes() {
  const made: number[] = [];
  const closed: number[] = [];
  /** Each adapter's `invalidate`, as `n: path,path`. */
  const heard: string[] = [];
  /** Each adapter made, in turn. */
  const adapters: RunnerAdapter[] = [];
  const config = { unit: "{}", e2e: "{}" };
  /** Set: the next `create` waits for it. */
  let hold: Gate | null = null;
  const environment = (project: "unit" | "e2e", resolvedConfig: string): RunnerEnvironment => ({
    project,
    runnerName: "vitest",
    runnerVersion: "5.0.3",
    adapterVersion: "1",
    resolvedConfig,
    files: [],
  });
  const create = async (): Promise<RunnerAdapter> => {
    const held = hold;
    hold = null;
    await held?.wait;
    const n = made.length + 1;
    made.push(n);
    const values = { ...config };
    const adapter: RunnerAdapter = {
      name: "vitest",
      adapterVersion: "1",
      traits: NO_TRAITS,
      invalidate: async (paths) => {
        heard.push(`${n}: ${paths.map((p) => p.path).join(",")}`);
        return { recreatedProjects: paths.some((p) => p.path === CONFIG) ? ["unit"] : [] };
      },
      affected: async () => ({ direct: [], transitive: [] }),
      closure: async (testFile) => ({ testFile, paths: [`made-${n}`] }),
      enumerate: async () => [],
      testFiles: async () => [],
      environment: async () => [environment("unit", values.unit), environment("e2e", values.e2e)],
      run: async (files) => ({ ...REPORT, completedFiles: [...files] }),
      close: async () => {
        closed.push(n);
      },
    };
    adapters.push(adapter);
    return adapter;
  };
  return {
    made,
    closed,
    heard,
    adapters,
    config,
    create,
    /** The next `create` waits until the returned gate is released. */
    holdNext: (): Gate => {
      hold = gate();
      return hold;
    },
  };
}

/** A recovering runner over `f`'s adapters that closes one idle for `IDLE`, as the fast instance does. */
export function idleRunner(f: ReturnType<typeof fakes>) {
  return createRecoveringRunner({
    name: "vitest",
    adapterVersion: "1",
    traits: NO_TRAITS,
    create: f.create,
    onFailure: () => {},
    idleMs: () => IDLE,
  });
}
