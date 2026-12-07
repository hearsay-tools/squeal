import { describe, expect, it, onTestFinished, vi } from "vitest";
import type {
  AssemblyHost,
  AssemblyParts,
} from "../../src/core/daemon/runner-assembly/assemble.js";
import type { DaemonRemote, LaneSpec } from "../../src/core/runner-host/remote/daemon-lane.js";
import {
  addCommandHold,
  type CommandHoldEntry,
  readCommandHolds,
  removeCommandHold,
} from "../../src/core/scheduler/hold-rows.js";
import type { EpochMs, WorktreeId } from "../../src/core/types/common.js";
import type {
  DaemonRequest,
  DaemonResponse,
  ExecBeginOutcome,
  ExecBeginResponse,
  ExecEndResponse,
} from "../../src/core/types/daemon.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { CODE_OFF } from "../helpers/policy.js";

let nextParts: AssemblyParts | undefined;
let failPlacement: Error | null = null;

vi.mock("../../src/core/daemon/runner-assembly/assemble.js", async (importOriginal) => {
  const actual =
    await importOriginal<typeof import("../../src/core/daemon/runner-assembly/assemble.js")>();
  return {
    ...actual,
    assembleRunners: (host: AssemblyHost, parts?: AssemblyParts) =>
      actual.assembleRunners(host, parts ?? nextParts),
  };
});

vi.mock("../../src/core/scheduler/hold-rows.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/scheduler/hold-rows.js")>();
  return {
    ...actual,
    setCommandHoldPlacement: (...args: Parameters<typeof actual.setCommandHoldPlacement>) => {
      if (failPlacement !== null) throw failPlacement;
      return actual.setCommandHoldPlacement(...args);
    },
  };
});

const { requestDaemon } = await import("../../src/core/daemon/client.js");
const { startDaemon } = await import("../../src/core/daemon/daemon.js");
const { createFixtureRepo, waitFor, withStore } = await import("./helpers.js");

/*
 * Row 030-03 (spec 030 D3): the daemon's `exec-begin` and `exec-end`
 * against a fake remote. A begin needs the command's hold in the store, is
 * answered `local` under `remote.allowed: false`, and records a remote
 * placement on the hold; after a heartbeat's read of the holds, a command
 * whose hold ended is freed (`execReconcile`).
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

const PLACED: ExecBeginOutcome = {
  placement: "remote",
  machineId: "vm-7",
  pool: "lan",
  ssh: { destination: "dev@lan", args: [] },
  treeRoot: "/srv/tree/root",
  envPath: "/srv/tree/node/bin:/usr/bin",
  nodeVersion: "v24.0.0",
  platform: "linux",
};

function hold(token: string, untilMs: number): CommandHoldEntry {
  return {
    token,
    since: Date.now() as EpochMs,
    until: (Date.now() + untilMs) as EpochMs,
    command: "node -v",
    wrapper: null,
    child: null,
  };
}

async function daemonWith(
  config: object = CODE_OFF,
  options: {
    readonly onBegin?: (token: string, repo: ReturnType<typeof createFixtureRepo>) => void;
  } = {},
) {
  const repo = createFixtureRepo({ files: { "squeal.config.json": JSON.stringify(config) } });
  onTestFinished(repo.cleanup);
  const begun: string[] = [];
  const ended: string[] = [];
  const reconciled: string[][] = [];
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
    beginExit: () => {},
    release: async () => {},
    execBegin: async (token) => {
      begun.push(token);
      options.onBegin?.(token, repo);
      return PLACED;
    },
    execEnd: async (token) => {
      ended.push(token);
      return { kind: "swept", deleted: 3 };
    },
    execReconcile: async (live) => {
      reconciled.push([...live].sort());
    },
  };
  nextParts = { vitest, remote: () => remote };
  onTestFinished(() => {
    nextParts = undefined;
  });
  const daemon = await startDaemon({
    root: repo.root,
    env: repo.env,
    log: () => {},
    timings: { heartbeatMs: 200 },
  });
  if ("reason" in daemon) throw new Error(daemon.message);
  onTestFinished(async () => {
    await daemon.stop("stop-requested");
  });
  await daemon.ready;
  const ask = (request: DaemonRequest) => requestDaemon(daemon.socketPath, request, 5_000);
  /** The request's state once settled, through its `-status` re-asks. */
  const settle = async <T extends ExecBeginResponse | ExecEndResponse>(
    request: DaemonRequest,
  ): Promise<T> => {
    let answer = (await ask(request)) as DaemonResponse;
    if (!answer.ok) throw new Error(answer.error);
    const { requestId } = answer as T;
    const status = `${request.type}-status` as "exec-begin-status" | "exec-end-status";
    await waitFor(
      async () => {
        answer = (await ask({ type: status, requestId })) as DaemonResponse;
        return answer.ok && (answer as T).settled;
      },
      5_000,
      `${request.type} settled`,
    );
    return answer as T;
  };
  const worktreeId = repo.worktreeId as WorktreeId;
  return { repo, worktreeId, begun, ended, reconciled, settle };
}

describe("exec-begin and exec-end on the daemon (row 030-03)", () => {
  it("refuses a begin whose token holds nothing, and asks no remote", async () => {
    const d = await daemonWith();
    const answer = await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "nobody" });
    expect(answer.outcome).toBeNull();
    expect(answer.error).toMatch(/no squeal hold of token nobody holds this worktree/);
    expect(d.begun).toEqual([]);
  });

  it("places a held command on the remote, records it on the hold, and ends it", async () => {
    const d = await daemonWith();
    withStore(d.repo, (store) => addCommandHold(store, d.worktreeId, hold("t1", 60_000)));
    const begun = await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "t1" });
    expect(begun.error).toBeNull();
    expect(begun.outcome).toEqual(PLACED);
    expect(d.begun).toEqual(["t1"]);
    const [entry] = withStore(d.repo, (store) => readCommandHolds(store, d.worktreeId));
    expect(entry).toMatchObject({ token: "t1", placement: "remote", remoteMachineId: "vm-7" });
    const ended = await d.settle<ExecEndResponse>({ type: "exec-end", token: "t1" });
    expect(ended.outcome).toEqual({ kind: "swept", deleted: 3 });
    expect(d.ended).toEqual(["t1"]);
  });

  it("answers local under remote.allowed: false, and never asks the remote", async () => {
    const d = await daemonWith({ ...CODE_OFF, remote: { allowed: false } });
    withStore(d.repo, (store) => addCommandHold(store, d.worktreeId, hold("t1", 60_000)));
    const begun = await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "t1" });
    expect(begun.outcome).toEqual({
      placement: "local",
      reason: "remote lanes are forbidden here (remote.allowed: false)",
    });
    expect(d.begun).toEqual([]);
  });

  it("unwinds remote placement and refuses when recording placement on the hold fails (review 0.1.777 S2)", async () => {
    const d = await daemonWith();
    withStore(d.repo, (store) => addCommandHold(store, d.worktreeId, hold("t1", 60_000)));
    failPlacement = new Error("SQLITE_BUSY: database is locked");
    onTestFinished(() => {
      failPlacement = null;
    });
    const begun = await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "t1" });
    expect(begun.error).toBeNull();
    expect(begun.outcome).toEqual({
      placement: "refused",
      reason: expect.stringMatching(/could not record remote placement on the hold:.*SQLITE_BUSY/),
    });
    expect(d.begun).toEqual(["t1"]);
    expect(d.ended).toEqual(["t1"]);
    const [entry] = withStore(d.repo, (store) => readCommandHolds(store, d.worktreeId));
    expect(entry?.placement).toBeUndefined();
  });

  it("reconciles and frees the sole remote lane when its hold disappears during begin (review 0.1.777-r2 B3)", async () => {
    const d = await daemonWith(CODE_OFF, {
      onBegin: (token, repo) => {
        if (token === "gone-during-begin") {
          withStore(repo, (store) =>
            removeCommandHold(store, repo.worktreeId as WorktreeId, token),
          );
        }
      },
    });
    withStore(d.repo, (store) =>
      addCommandHold(store, d.worktreeId, hold("gone-during-begin", 60_000)),
    );
    const answer = await d.settle<ExecBeginResponse>({
      type: "exec-begin",
      token: "gone-during-begin",
    });
    expect(answer.outcome).toBeNull();
    expect(answer.error).toMatch(/ended while its command was placed/);
    expect(d.begun).toEqual(["gone-during-begin"]);
    expect(d.reconciled).toContainEqual([]);
    // A later hold can begin normally after the lost hold's lane was freed.
    withStore(d.repo, (store) => addCommandHold(store, d.worktreeId, hold("next-exec", 60_000)));
    const next = await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "next-exec" });
    expect(next.error).toBeNull();
    expect(next.outcome).toEqual(PLACED);
  });

  it("frees a command whose hold passed its bound at the next heartbeat", async () => {
    const d = await daemonWith();
    withStore(d.repo, (store) => {
      addCommandHold(store, d.worktreeId, hold("short", 1_500));
      addCommandHold(store, d.worktreeId, hold("long", 60_000));
    });
    await d.settle<ExecBeginResponse>({ type: "exec-begin", token: "short" });
    // Until a command was placed, a hold's read frees nothing and reads no more.
    expect(d.reconciled).toEqual([]);
    await waitFor(
      () => d.reconciled.at(-1)?.join(",") === "long",
      10_000,
      "a heartbeat's reconcile without the ended hold",
    );
    expect(
      withStore(d.repo, (store) => readCommandHolds(store, d.worktreeId)).map((e) => e.token),
    ).toEqual(["long"]);
    // Freed once: later heartbeats find no placed command and reconcile nothing.
    const freed = d.reconciled.length;
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(d.reconciled).toHaveLength(freed);
  });
});
