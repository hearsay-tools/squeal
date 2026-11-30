import { createNodeTestAdapter } from "../../runners/node-test/adapter.js";
import type { NodeTestCoverage } from "../../runners/node-test/coverage.js";
import { nodeTestTraits } from "../../runners/node-test/traits.js";
import { NODE_TEST_ADAPTER_VERSION } from "../../runners/node-test/version.js";
import { createHostedNodeTest } from "../runner-host/process-host.js";
import type { RelativePath } from "../types/common.js";
import type { NodeTestProject, PolicyInputs } from "../types/policy.js";
import {
  baseAdapterOptions,
  defineProcessRunners,
  type RemoteWrap as ProcessRemoteWrap,
  type ProcessRunnersOptions,
} from "./process-runners.js";

export type RemoteWrap = ProcessRemoteWrap;
type ClosureFiles = readonly (readonly [RelativePath, readonly string[]])[];

export interface NodeTestRunnersOptions extends ProcessRunnersOptions {
  readonly inputs?: () => PolicyInputs;
  readonly coverage?: NodeTestCoverage;
  readonly closures?: (project: string, files: ClosureFiles) => void;
}
export type LocalNodeTestOptions = Pick<
  NodeTestRunnersOptions,
  "root" | "tempDir" | "childEnv" | "tierSize" | "inputs" | "host" | "note"
>;

/** Dedicated local node:test adapter for dormant listing (026 D27.1; `signal` ends a starting host, 0.1.680). */
export const localNodeTestAdapter = (
  p: NodeTestProject,
  o: LocalNodeTestOptions,
  signal?: AbortSignal,
) => openAdapter(p, o, signal);

function openAdapter(p: NodeTestProject, o: NodeTestRunnersOptions, signal?: AbortSignal) {
  const opts = {
    ...baseAdapterOptions(o),
    ...(o.inputs ? { inputs: o.inputs } : {}),
    ...(o.coverage ? { coverage: o.coverage } : {}),
    ...(o.closures ? { closures: (f: ClosureFiles) => o.closures?.(p.name, f) } : {}),
  };
  return o.host ? createHostedNodeTest(o.host, p, opts, signal) : createNodeTestAdapter(p, opts);
}

/** Spec 020 D15.6 (row 020-16b): skips `prepare` entries and notes each name once. */
function opened(projects: () => readonly NodeTestProject[], note: (text: string) => void) {
  const noted = new Set<string>();
  return () =>
    projects().filter((p) => {
      if (p.prepare === undefined) return true;
      if (noted.has(p.name)) return false;
      noted.add(p.name);
      note(
        `node-test project ${JSON.stringify(p.name)} has a prepare command, so Squeal does not run its tests in the background; squeal code --base runs the prepare, then them`,
      );
      return false;
    });
}

export const { runners: createNodeTestRunners, set: createNodeTestRunnerSet } =
  defineProcessRunners<"node-test", NodeTestRunnersOptions>({
    kind: "node-test",
    adapterVersion: NODE_TEST_ADAPTER_VERSION,
    filter: opened,
    traits: (_p, o) => nodeTestTraits({ tierSize: o.tierSize }),
    create: (p, o) => openAdapter(p, o),
    hostStart: (_p, o) => ({ policy: () => (o.inputs ? { inputs: o.inputs() } : {}) }),
  });
