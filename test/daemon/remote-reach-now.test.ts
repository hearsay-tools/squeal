import { describe, expect, it, onTestFinished, vi } from "vitest";
import type {
  AssemblyHost,
  AssemblyParts,
} from "../../src/core/daemon/runner-assembly/assemble.js";
import type { DaemonRemote, LaneSpec } from "../../src/core/runner-host/remote/daemon-lane.js";
import type { DaemonRequest } from "../../src/core/types/daemon.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";

let nextParts: AssemblyParts | undefined;

vi.mock("../../src/core/daemon/runner-assembly/assemble.js", async (importOriginal) => {
  const actual =
    await importOriginal<typeof import("../../src/core/daemon/runner-assembly/assemble.js")>();
  return {
    ...actual,
    assembleRunners: (host: AssemblyHost, parts?: AssemblyParts) =>
      actual.assembleRunners(host, parts ?? nextParts),
  };
});

const { requestDaemon } = await import("../../src/core/daemon/client.js");
const { startDaemon } = await import("../../src/core/daemon/daemon.js");
const { createFixtureRepo, waitFor } = await import("./helpers.js");

/*
 * Row 026-108 S1 (#343): `squeal retry`, `squeal run --all` and `squeal
 * run <group>` reach the daemon's remote past its lanes' backoff
 * (`DaemonRemote.reachNow`) before the scheduler takes them; a status
 * read does not. The lanes' side is `lane-reach-now.test.ts`.
 */

const vitest: NonNullable<AssemblyParts["vitest"]> = async () => ({
  name: "vitest",
  adapterVersion: "0.0.0-test",
  traits: NO_TRAITS,
  invalidate: async () => ({ recreatedProjects: [] }),
  affected: async () => ({ direct: [], transitive: [] }),
  closure: async (testFile) => ({ testFile, paths: [] }),
  enumerate: async () => [],
  testFiles: async () => [],
  environment: async () => [],
  run: async () => ({
    end: "completed",
    durationMs: 0,
    results: [],
    completedFiles: [],
    fileErrors: [],
    failure: null,
  }),
  close: async () => {},
});

describe("an explicit request reaches the remote (row 026-108 S1)", () => {
  it("calls reachNow for retry, run --all and run <group>, not for a status read", async () => {
    const repo = createFixtureRepo();
    onTestFinished(repo.cleanup);
    let reaches = 0;
    const remote: DaemonRemote = {
      dormancy: {
        dormant: () => false,
        wake: () => {},
        waitsForLease: () => false,
        settled: async () => {},
        why: () => null,
        keptEagerBy: () => null,
      },
      wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => spec.local,
      sleepRemote: async () => ({ kind: "none", reason: "fake remote" }),
      reachNow: () => {
        reaches++;
      },
      beginExit: () => {},
      release: async () => {},
    };
    nextParts = { vitest, remote: () => remote };
    onTestFinished(() => {
      nextParts = undefined;
    });
    const daemon = await startDaemon({ root: repo.root, env: repo.env, log: () => {} });
    if ("reason" in daemon) throw new Error(daemon.message);
    onTestFinished(async () => {
      await daemon.stop("stop-requested");
    });
    await daemon.ready;

    const ask = (request: DaemonRequest) => requestDaemon(daemon.socketPath, request, 5_000);
    await ask({ type: "sync" });
    expect(reaches).toBe(0);

    await ask({ type: "retry" });
    await waitFor(() => reaches === 1, 3_000, "the retry's reach");
    await ask({ type: "run-all" });
    await waitFor(() => reaches === 2, 3_000, "run --all's reach");
    await ask({ type: "run-group", group: "tests" });
    await waitFor(() => reaches === 3, 3_000, "run <group>'s reach");
  });
});
