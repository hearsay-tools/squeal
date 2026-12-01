import { coverageOn } from "../../code/coverage/runtime.js";
import type { CoverageWriter } from "../../code/coverage/writer.js";
import { readDaemonNotes } from "../../notes.js";
import type { RunnerHostLaunch } from "../../runner-host/channel.js";
import type { ContainerWiring } from "../../runner-host/container/index.js";
import type { DaemonRemote } from "../../runner-host/remote/daemon-lane.js";
import type { storePaths } from "../../store/paths.js";
import type { RelativePath } from "../../types/common.js";
import * as jest from "../jest-runners.js";
import * as nodeTest from "../node-test-runners.js";
import type { createListedRunnerSets } from "../process-runners.js";
import * as pytest from "../pytest-runners.js";
import type { RecoveringRunner } from "../runner.js";
import type { RunnerSet } from "../runner-set.js";
import type { AssemblyHost } from "./assemble.js";

export type ProcessHost = { readonly launch: RunnerHostLaunch; readonly version: string };

/** Spec 021 D8: how node:test and pytest reach a local runner host, when the daemon has one. */
export function processHostOf(host: AssemblyHost): ProcessHost | undefined {
  const launch = host.options.runnerHost;
  return launch === undefined ? undefined : { launch, version: host.version };
}

/**
 * Row 023-40c (T2): a commit daemon's node:test adapters in this process,
 * telling each project's incomplete static closures to its asks; any other
 * daemon's in `host`, as before.
 */
function commitClosures(host: AssemblyHost, processHost: ProcessHost | undefined) {
  const start = host.commit;
  if (start === null) return { host: processHost };
  return {
    host: undefined,
    closures: (project: string, files: readonly (readonly [RelativePath, readonly string[]])[]) =>
      start.closures(
        project,
        files.map(([path]) => path),
      ),
  };
}

/** Row 011-78 (011 C10, *Projects at a reload*), row 011-451: one loop over the listed kinds. */
export function buildListedSets(
  host: AssemblyHost,
  remote: DaemonRemote | null,
  processHost: ProcessHost | undefined,
  inContainers: { readonly containers?: ContainerWiring },
  idleMs: () => number,
  pathsOf: typeof storePaths,
  makeListedSets: typeof createListedRunnerSets,
): RunnerSet<RecoveringRunner>[] {
  const { root, worktreeId, store, commonDir } = host.opened;
  const onRemote = remote === null ? {} : { remote: remote.wrap };
  const commonRunners = {
    root,
    host: processHost,
    idleMs,
    tempDir: host.opened.scratch.tempDir,
    childEnv: host.children.env,
    tierSize: () => host.policy().runner.tierSize,
    note: (text: string, topic?: string) => host.note(text, undefined, undefined, topic),
    ...onRemote,
    ...inContainers,
  };
  const stateDir = pathsOf(commonDir).dir;
  const runnerCoverage = {
    enabled: () => coverageOn(host.policy()),
    children: () => host.policy().coverage.children,
    collected: (run: Parameters<CoverageWriter["collected"]>[0]) => host.coverage()?.collected(run),
  };
  return makeListedSets(() => host.policy(), {
    "node-test": (projects) =>
      nodeTest.createNodeTestRunnerSet(projects, {
        ...commonRunners,
        // Spec 023 D7.3 (row 023-40c, T2): a commit daemon's node:test adapters stay in this
        // process, so they tell their incomplete static closures to its asks.
        ...commitClosures(host, processHost),
        inputs: () => host.policy().inputs,
        coverage: runnerCoverage,
      }),
    pytest: (projects) =>
      pytest.createPytestRunnerSet(projects, {
        ...commonRunners,
        stateDir,
        latestNote: (topic) =>
          readDaemonNotes(store, worktreeId).findLast((n) => n.topic === topic)?.text,
      }),
    jest: (projects) =>
      jest.createJestRunnerSet(projects, {
        ...commonRunners,
        stateDir,
        observe: () => host.policy().observe.runtimeInputs,
        coverage: runnerCoverage,
      }),
  });
}
