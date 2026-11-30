import { createPytestAdapter } from "../../runners/pytest/adapter.js";
import { pytestTraits } from "../../runners/pytest/traits.js";
import { PYTEST_ADAPTER_VERSION } from "../../runners/pytest/version.js";
import { createHostedPytest, pytestEnvironmentTopic } from "../runner-host/process-host.js";
import type { AbsolutePath } from "../types/common.js";
import {
  batchOf,
  cacheDirFor,
  defineProcessRunners,
  type ProcessRunnersOptions,
} from "./process-runners.js";

/** Where one worktree's project keeps pytest's cache and bytecode (`PYTHONPYCACHEPREFIX`). */
export const pytestCacheDir = cacheDirFor("pytest");

export interface PytestRunnersOptions extends ProcessRunnersOptions {
  readonly stateDir: AbsolutePath;
  readonly latestNote?: (topic: string) => string | undefined;
}

export const { runners: createPytestRunners, set: createPytestRunnerSet } = defineProcessRunners<
  "pytest",
  PytestRunnersOptions
>({
  kind: "pytest",
  adapterVersion: PYTEST_ADAPTER_VERSION,
  traits: ({ batchSize }, o) => pytestTraits({ tierSize: o.tierSize, batchSize: () => batchSize }),
  create(p, o, base) {
    const opts = {
      ...base,
      ...(o.latestNote === undefined ? {} : { latestNote: o.latestNote }),
      cacheDir: pytestCacheDir(o.stateDir, o.root, p.name),
    };
    return o.host === undefined
      ? createPytestAdapter(p, { ...opts, ...batchOf(p.batchSize) })
      : createHostedPytest(o.host, p, opts);
  },
  hostStart(p, o, { cacheDir }) {
    const topic = pytestEnvironmentTopic(p);
    const latest = o.latestNote?.(topic);
    return {
      process: { cacheDir, ...(latest === undefined ? {} : { latestNotes: { [topic]: latest } }) },
    };
  },
});
