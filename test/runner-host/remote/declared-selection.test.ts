import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { remoteHostOver } from "../../../src/core/runner-host/remote/connect.js";
import { withRemoteLane } from "../../../src/core/runner-host/remote/lane.js";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import type { RunnerAdapter, RunOptions, RunReport } from "../../../src/core/types/runner.js";
import type { Scheduler } from "../../../src/core/types/scheduler.js";
import { type CatchUpFile, catchUpRepo, catchUpSide } from "../../scheduler/catch-up-fixture.js";
import { inProcessHost, POLICY } from "../fake-channel.js";
import { until } from "./lane-fixture.js";

/*
 * Review 0.1.800 B1 (row 018-106; spec 021 D11): a remote run proves the
 * declared inputs of the key its run was selected at, never the selection
 * after it. A real scheduler and its keys select the run; a real lane over
 * a real proxy and tree host runs it, wired as the daemon wires them
 * (`runner-assembly/remote.ts`: `declaredInputs` asks the scheduler by the
 * run's id). The run's planning (the closure, here or under D8.3 there)
 * waits while the policy drops `inputs`, or a file joins the glob, and the
 * scheduler takes that change in. Then the run goes on.
 *
 * Before the repair the lane read the live selection after that wait: with
 * `inputs` dropped it proved no declared input, so the remote's other bytes
 * at `ci/lib.sh` stood; with a file added it proved the newer key's inputs.
 * No message to the host gains a field: the paths fill its `expected` list.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-declared-selection-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "test/a.test.ts";
const LIB = "ci/lib.sh";
const ADDED = "ci/args.sh";
const FILES: readonly CatchUpFile[] = [{ path: A, ms: 10, imports: ["src/core.ts"] }];
const DECLARING: Partial<Policy> = { inputs: { "test/**/*.test.ts": ["ci/**"] } };
/** Every field a run request to the host carried before row 018-106: nothing may join them. */
const RUN_FIELDS = new Set([
  "runId",
  "logDir",
  "timeoutMs",
  "lane",
  "priority",
  "childEnv",
  "observeIgnored",
  "workers",
  "background",
  "checks",
  "alive",
  "beforeForce",
  "expected",
  "admitted",
  "admitToken",
  "createdByRun",
]);

type Change = "inputs removed" | "file added";
type Planning = "local" | "remote";

let n = 0;
/**
 * A scheduler over a repository holding `ci/lib.sh`, which every test file
 * declares, whose runner is a remote lane. The first run's closure call
 * (where `planning` plans) waits until `go()`; `reached` resolves when it
 * waits. `expected` holds each run request's `expected` paths, and `sent`
 * every message the daemon wrote to the host.
 */
async function laneUnderScheduler(planning: Planning) {
  const repo = catchUpRepo(FILES, [LIB]);
  const remoteRoot = join(scratch, `r${++n}`, "root");
  mkdirSync(remoteRoot, { recursive: true });
  let next: Policy | null = null;
  let scheduler: Scheduler | null = null;
  let waiting: () => void = () => {};
  const reached = new Promise<void>((resolve) => {
    waiting = resolve;
  });
  let go: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    go = resolve;
  });
  let planned = 0;
  /** Whether a run of the lane is in flight: its closure calls plan it; others key files. */
  let running = 0;
  /** The closure call that plans the first run waits at the gate. */
  const planningWait = async () => {
    if (running === 0 || ++planned > 1) return;
    waiting();
    await gate;
  };
  const expected: string[][] = [];
  /** The id of each run the lane was handed. */
  const runIds: string[] = [];
  const logs: string[] = [];
  const sent: unknown[] = [];
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    cancels: false,
    policy: DECLARING,
    scheduler: {
      reloadPolicy: (changes) =>
        changes.some((c) => c.path === "squeal.config.json") ? next : null,
    },
    wrapRunner: (runner) => {
      // Its methods bound to the runner, whose private fields a proxy lacks.
      const local = new Proxy(runner, {
        get: (target, key) => {
          if (key === "name") return "vitest";
          if (key === "closure" && planning === "local")
            return async (file: TestFileRef) => {
              await planningWait();
              return runner.closure(file);
            };
          const value: unknown = Reflect.get(target, key);
          return typeof value === "function" ? value.bind(target) : value;
        },
      }) as RunnerAdapter;
      const connect = async () => {
        const host = inProcessHost(
          async () => ({
            ...local,
            closure: async (file: TestFileRef) => {
              if (planning === "remote") await planningWait();
              return runner.closure(file);
            },
            environment: () => runner.environment(),
            run: (files: readonly TestFileRef[], options: RunOptions) => runner.run(files, options),
          }),
          "0.0.0-test",
          { tree: createTreeHost(remoteRoot, () => {}) },
        );
        onTestFinished(() => host.channel.kill());
        const output = new PassThrough();
        output.setEncoding("utf8");
        host.channel.output.on("data", (chunk: string) => output.write(chunk));
        const write = host.channel.write;
        const remote = await remoteHostOver(
          {
            ...host.channel,
            output,
            write: (line: string) => {
              sent.push(JSON.parse(line.slice(line.indexOf("{"))));
              write(line);
            },
          },
          "v-test",
          {
            target: { destination: "box" },
            version: "0.0.0-test",
            root: repo.main,
            runner: "vitest",
            options: { childEnv: {} },
            policy: () => POLICY,
          },
        );
        const run = remote.adapter.run.bind(remote.adapter);
        remote.adapter.run = async (files, options) => {
          expected.push(Object.keys((options as { expected?: object }).expected ?? {}).sort());
          return (await run(files, options)) as RunReport;
        };
        return remote;
      };
      const lane = withRemoteLane({
        target: "box",
        whenLost: "not-run",
        root: repo.main,
        version: "0.0.0-test",
        local,
        connect,
        awaitConnect: true,
        // An edit's run goes there too: the start only looks results up.
        lanes: ["edit", "background"],
        planning,
        allowlist: () => [],
        status: () => {},
        log: (text) => logs.push(text),
        // As `runner-assembly/remote.ts` wires it.
        declaredInputs: (file, runId) => scheduler?.declaredInputs?.(file, runId) ?? null,
      });
      onTestFinished(() => lane.close());
      const run = lane.run.bind(lane);
      lane.run = async (files, options) => {
        runIds.push(options.runId);
        running++;
        try {
          return await run(files, options);
        } finally {
          running--;
        }
      };
      return lane;
    },
  });
  scheduler = side.scheduler;
  return {
    side,
    remoteRoot,
    reached,
    go,
    expected,
    runIds,
    logs,
    sent,
    /** The policy a reload of `squeal.config.json` gives. */
    reloadTo: (policy: Policy) => {
      next = policy;
    },
  };
}

/**
 * Starts the scheduler, then an edit of `src/core.ts` runs `A` there: its
 * planning waits at the gate. Resolves once it waits, with the edit's batch.
 */
async function runWaiting(s: Awaited<ReturnType<typeof laneUnderScheduler>>) {
  await s.side.scheduler.start();
  await s.side.quiet();
  const edited = s.side.edit("watch", "src/core.ts");
  await s.reached;
  return edited;
}

/** Applies `change` while the first run waits in its planning, as the scheduler takes it in. */
async function interleave(s: Awaited<ReturnType<typeof laneUnderScheduler>>, change: Change) {
  if (change === "inputs removed") {
    s.reloadTo({ ...DEFAULT_POLICY, inputs: [] });
    await s.side.edit("watch", "squeal.config.json");
  } else {
    await s.side.edit("watch", ADDED);
  }
}

describe.each<Planning>(["local", "remote"])(
  "a remote run's declared inputs across its planning wait, %s planning (review 0.1.800 B1)",
  (planning) => {
    it("proves the selected key's declared input after the policy dropped inputs", async () => {
      const s = await laneUnderScheduler(planning);
      const edited = await runWaiting(s);
      writeFileSync(join(s.remoteRoot, LIB), "other bytes there\n");
      await interleave(s, "inputs removed");
      s.go();
      await edited;
      await until(() => s.expected.length > 0, 20_000);
      // The selected key held `ci/lib.sh`: its proof did too, and repaired the remote's bytes.
      expect(s.expected[0]).toContain(LIB);
      await s.side.quiet();
      expect(s.logs).toContain(`remote box: tree differs at ${LIB}; sending again`);
      expect(readFileSync(join(s.remoteRoot, LIB), "utf8")).toBe(
        readFileSync(join(s.side.root, LIB), "utf8"),
      );
    });

    it("proves the selected key's declared inputs, not the newer key's, after a file joined the glob", async () => {
      const s = await laneUnderScheduler(planning);
      const edited = await runWaiting(s);
      await interleave(s, "file added");
      s.go();
      await edited;
      await until(() => s.expected.length > 0, 20_000);
      // The first run was selected before the add: its proof is that key's, without the new file.
      expect(s.expected[0]).toContain(LIB);
      expect(s.expected[0]).not.toContain(ADDED);
      // The newer key gets a run of its own, which proves the added file.
      await s.side.quiet();
      await s.side.edit("watch", "src/core.ts");
      await until(() => s.expected.length > 1, 20_000);
      expect(s.expected.at(-1)).toEqual(expect.arrayContaining([LIB, ADDED]));
      // A run's selection is held while it is in flight, never after its end.
      await s.side.quiet();
      const ref = { project: "", path: A };
      for (const runId of s.runIds)
        expect(s.side.scheduler.declaredInputs?.(ref, runId)).toBeNull();
    });
  },
  60_000,
);

describe("a remote run's messages to the host (Spec 032's frozen protocol)", {
  timeout: 60_000,
}, () => {
  it("carry the declared selection only as expected paths: a run request has no new field", async () => {
    const s = await laneUnderScheduler("local");
    const edited = await runWaiting(s);
    s.go();
    await edited;
    await until(() => s.expected.length > 0, 20_000);
    // `HostRequest`: `m` the method, `a` its arguments; a run's are its files and options.
    const runs = s.sent.filter(
      (m): m is { a: [unknown, Record<string, unknown>] } => (m as { m?: unknown }).m === "run",
    );
    expect(runs.length).toBeGreaterThan(0);
    for (const run of runs) {
      expect(Object.keys(run.a[1]).filter((key) => !RUN_FIELDS.has(key))).toEqual([]);
    }
    expect(JSON.stringify(s.sent)).not.toMatch(/"declared/);
  });
});
