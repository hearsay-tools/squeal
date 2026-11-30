import { createJestAdapter } from "../../runners/jest/adapter.js";
import { jestTraits } from "../../runners/jest/traits.js";
import { JEST_ADAPTER_VERSION } from "../../runners/jest/version.js";
import type { RunnerCoverageOptions } from "../code/coverage/types.js";
import { createHostedJest } from "../runner-host/process-host.js";
import type { AbsolutePath } from "../types/common.js";
import {
  batchOf,
  cacheDirFor,
  defineProcessRunners,
  type ProcessRunnersOptions,
} from "./process-runners.js";

/** Where one worktree's Jest project keeps its wrapper config and transform cache (028 D4.1). */
export const jestCacheDir = cacheDirFor("jest");

export interface JestRunnersOptions extends ProcessRunnersOptions {
  readonly stateDir: AbsolutePath;
  readonly observe: () => boolean;
  readonly coverage?: RunnerCoverageOptions;
}

export const { runners: createJestRunners, set: createJestRunnerSet } = defineProcessRunners<
  "jest",
  JestRunnersOptions
>({
  kind: "jest",
  adapterVersion: JEST_ADAPTER_VERSION,
  traits: ({ batchSize }, o) => jestTraits({ tierSize: o.tierSize, batchSize: () => batchSize }),
  create(p, o, base) {
    const opts = {
      ...base,
      observe: o.observe,
      cacheDir: jestCacheDir(o.stateDir, o.root, p.name),
      ...(o.coverage === undefined ? {} : { coverage: o.coverage }),
    };
    return o.host === undefined
      ? createJestAdapter(p, { ...opts, ...batchOf(p.batchSize) })
      : createHostedJest(o.host, p, opts);
  },
  hostStart: (_p, o, { cacheDir, remote }) => ({
    process: { cacheDir, ...(remote && o.coverage !== undefined ? { coverage: true } : {}) },
    policy: () => ({
      observe: o.observe(),
      ...(remote ? { coverage: o.coverage?.enabled() ?? false } : {}),
    }),
  }),
});
