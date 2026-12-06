import { readHead } from "../../src/core/daemon-loop/head.js";
import { NotRunError } from "../../src/core/not-run.js";
import { createScheduler } from "../../src/core/scheduler/scheduler.js";
import { createStateSink } from "../../src/core/state/sink.js";
import { isStoreOpenFailure, openStore } from "../../src/core/store/open.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import { daemonIncarnation } from "../../src/core/types/daemon.js";
import type { NotRunReason } from "../../src/core/types/not-run.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import type { DaemonRecord } from "../../src/core/types/store-records.js";

/*
 * Row 026-108 R3 (review 0.1.762, B2-R2): the predecessor daemon of
 * `recovery-handover.test.ts`, a process of its own so the test can kill
 * it. It registers itself on the worktree with `token`, starts a real
 * scheduler over the shared store and answers the remote's environment;
 * every other planning call refuses with the outage. On `retry` it takes
 * the stored requests (`requestRetries`), and that request's planning
 * waits forever: it sends `held`, and the test kills it there.
 *
 * argv: the worktree's root, its id, the pool directory, the start token.
 * It imports no vitest module: `recovery-fixture.ts`'s `lostReason` is
 * repeated here.
 */

const lostReason: NotRunReason = {
  kind: "not-planned",
  remote: "agent37",
  state: "unreachable",
  why: "the host ended",
  since: "2026-11-29T22:26:56.929Z",
};

const [root, worktreeId, poolDir, token] = process.argv.slice(2) as [
  AbsolutePath,
  WorktreeId,
  string,
  string,
];
const send = (message: object) => process.send?.(message);
const commonDir = `${root}/.git`;
const opened = openStore(commonDir, { busyTimeoutMs: 10_000 });
if (isStoreOpenFailure(opened)) throw new Error(`store: ${JSON.stringify(opened)}`);
const store = opened;
const daemon: DaemonRecord = {
  socketPath: `/tmp/squeal-predecessor-${worktreeId}.sock` as AbsolutePath,
  startedAt: Date.now() as EpochMs,
  heartbeatAt: Date.now() as EpochMs,
  heartbeatIntervalMs: 60_000,
  squealVersion: "0.0.0-test",
  token,
};
store.worktrees.setDaemon(worktreeId, daemon);
setInterval(() => store.worktrees.heartbeat(worktreeId, Date.now() as EpochMs), 12_000);

let hold = false;
const plan = async (): Promise<never> => {
  if (hold) {
    send({ kind: "held" });
    await new Promise(() => {});
  }
  throw new NotRunError(lostReason);
};
const runner = {
  name: "catch-up",
  adapterVersion: "1",
  environment: async () =>
    hold
      ? plan()
      : [
          {
            project: "",
            runnerName: "catch-up",
            runnerVersion: "1",
            adapterVersion: "1",
            resolvedConfig: "{}",
            files: ["config.json"],
          },
        ],
  testFiles: plan,
  closure: plan,
  affected: plan,
  invalidate: async () => ({ recreatedProjects: [] }),
  enumerate: async () => [],
  run: async () => {
    throw new Error("unexpected run");
  },
  close: async () => {},
} as unknown as RunnerAdapter;

const scheduler = createScheduler({
  root,
  worktreeId,
  store,
  runner,
  sink: createStateSink(store),
  policy: DEFAULT_POLICY,
  squealVersion: "0.0.0-test",
  incarnation: daemonIncarnation({ ...daemon, token }),
  runsDir: storePaths(commonDir).runsDir,
  head: () => readHead(root),
  capacity: { dir: poolDir, hostSlots: 1, host: null, cpus: 64 },
});
await scheduler.start();
await scheduler.rest();
process.on("message", (message) => {
  if (message !== "retry") return;
  hold = true;
  void scheduler
    .requestRetries()
    .catch((error: unknown) => send({ kind: "error", error: String(error) }));
});
send({ kind: "ready" });
