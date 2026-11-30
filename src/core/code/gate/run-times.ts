import type { RunnerAdapter } from "../../types/runner.js";
import type { GateRunner } from "./report.js";
import type { GateAdapters } from "./runners.js";

/*
 * Spec 020 row 020-44 (#196): each runner kind's run time, with its runs at
 * once.
 */

/**
 * The adapters, each runner's `run` timed into `durations` (D7's run
 * durations): the time any run of the runner kind ran, so node:test
 * entries that run at once count once (D18 as amended, row 020-44).
 */
export function timed(
  adapters: GateAdapters,
  durations: Partial<Record<GateRunner, number>>,
): GateAdapters {
  const running = new Map<GateRunner, { count: number; since: number }>();
  const begin = (runner: GateRunner) => {
    const now = running.get(runner) ?? { count: 0, since: performance.now() };
    if (now.count === 0) now.since = performance.now();
    now.count += 1;
    running.set(runner, now);
  };
  const end = (runner: GateRunner) => {
    const now = running.get(runner);
    if (now === undefined) return;
    now.count -= 1;
    if (now.count > 0) return;
    const ms = Math.round(performance.now() - now.since);
    durations[runner] = (durations[runner] ?? 0) + ms;
  };
  const wrap = (runner: GateRunner, adapter: RunnerAdapter): RunnerAdapter =>
    new Proxy(adapter, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key, target);
        if (typeof value !== "function") return value;
        if (key !== "run") return value.bind(target);
        return async (...args: Parameters<RunnerAdapter["run"]>) => {
          begin(runner);
          try {
            return await target.run(...args);
          } finally {
            end(runner);
          }
        };
      },
    });
  return {
    vitest: async (options) => wrap("vitest", await adapters.vitest(options)),
    nodeTest: async (project, options) =>
      wrap("node-test", await adapters.nodeTest(project, options)),
  };
}
