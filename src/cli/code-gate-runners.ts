import { coverageOn, coverageProvider } from "../core/code/coverage/runtime.js";
import type { GateAdapters } from "../core/code/gate/runners.js";
import type { IncompleteClosure } from "../core/code/gate/select-closures.js";
import type { GateKeying } from "../core/code/gate/with-stores.js";
import { runsVitest } from "../core/daemon/runner.js";
import { daemonVitestOptions } from "../core/daemon/vitest-options.js";
import type { AbsolutePath } from "../core/types/common.js";
import type { Policy } from "../core/types/policy.js";
import type { RunnerAdapter } from "../core/types/runner.js";
import { createNodeTestAdapter } from "../runners/node-test/adapter.js";
import { createVitestAdapter } from "../runners/vitest/index.js";
import { OBSERVED_ADAPTER_SUFFIX } from "../runners/vitest/observe.js";

/*
 * Spec 020 (row 020-70): the runners' table for the gate and its keyers.
 * `src/core/code/` imports no runner's folder (row 016-36), so the CLI owns
 * the adapters and hands them into the core.
 */

/** The runners' adapters as the CLI gives them to the collector (D3.2). */
export const ADAPTERS: GateAdapters = {
  vitest: createVitestAdapter,
  nodeTest: createNodeTestAdapter,
};

/**
 * The adapters a daemon builds in `root` under `policy`, as far as they key:
 * Vitest's when it would run Vitest (`runsVitest`), with the daemon's options;
 * then one per `nodeTest` project. Neither runs a test here, and Vitest writes
 * no results cache.
 */
export async function daemonAdapters(
  root: AbsolutePath,
  policy: Policy,
  tempDir: AbsolutePath,
  /**
   * Row 023-35 (T2): told each node:test project's files with an incomplete
   * static closure; with it, the adapter tells no note of its own.
   */
  closures?: (project: string, files: readonly IncompleteClosure[]) => void,
): Promise<RunnerAdapter[]> {
  const coverage = {
    enabled: () => coverageOn(policy),
    children: () => policy.coverage.children,
    collected: () => {},
  };
  const adapters: RunnerAdapter[] = [];
  try {
    if (runsVitest(root, policy)) {
      const options = daemonVitestOptions({
        root,
        policy: () => policy,
        provider: coverageProvider(),
        tempDir,
      });
      adapters.push(await createVitestAdapter({ ...options, cache: false }));
    }
    for (const project of policy.nodeTest) {
      const nodeTest = await createNodeTestAdapter(project, {
        root,
        concurrency: () => policy.runner.tierSize,
        inputs: () => policy.inputs,
        tempDir,
        coverage,
        ...(closures === undefined ? {} : { closures: (files) => closures(project.name, files) }),
      });
      adapters.push(nodeTest);
    }
    return adapters;
  } catch (error) {
    await Promise.allSettled(adapters.map((a) => a.close()));
    throw error;
  }
}

/** The runner-specific keying values the CLI hands to the core gate (row 020-70). */
export const GATE_KEYING: GateKeying = {
  adapters: daemonAdapters,
  observedSuffix: OBSERVED_ADAPTER_SUFFIX,
};
