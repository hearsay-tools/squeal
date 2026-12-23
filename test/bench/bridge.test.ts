import { join } from "node:path";
import { expect, it } from "vitest";

const { driver } = await import("../../bench/bridge.mjs" as string);
const { idOf } = await import("../../bench/evidence.mjs" as string);
const plugin = join(import.meta.dirname, "../../plugins/claude-code");
const o = {
  backend: "rust",
  plugin,
  "squeal-bin": "/cli",
  files: "500",
  profile: "oxlint",
};
const env = { HOME: "/fixture/home", PATH: "/bin", XDG_RUNTIME_DIR: "/run" };
const root = "/fixture/main";
it("uses only shipping commands, pins live Stats, and stops every worktree", async () => {
  const calls: string[][] = [];
  const invoke = async (cmd: string, argv: string[], options: { cwd: string }) => {
    calls.push([cmd, options.cwd, ...argv]);
    return { code: 0, stdout: "{}" };
  };
  const roots = [root, "/fixture/peer"];
  const registrations = roots.map((path) => ({
    registration: idOf(path).repeat(2),
    worktree: idOf(path),
    phase: "active",
    trace: {},
    hostPids: [],
  }));
  const seen: (string | undefined)[] = [];
  const stats = async (pins: { server?: string }) => {
    expect(pins).toMatchObject({ runtime: "/run", clone: idOf(`${root}/.git`) });
    seen.push(pins.server);
    return { server: "a".repeat(32), roots: registrations, writers: {} };
  };
  const bridge = driver(o, root, env, invoke, stats);
  for (const path of roots) await bridge.start(path, () => {});
  await bridge.full();
  await bridge.status(root);
  await bridge.stats();
  expect(seen).toEqual([undefined, "a".repeat(32)]);
  registrations.pop();
  await expect(bridge.stats()).rejects.toThrow(/lost registration/);
  await bridge.stop(roots);
  expect(calls).toEqual([
    ["/cli", root, "start"],
    ["/cli", roots[1], "start"],
    ["/cli", root, "run", "--all", "--wait", "600000"],
    ["/cli", root, "status", "--json"],
    ["/cli", root, "stop"],
    ["/cli", roots[1], "stop"],
  ]);
  expect(bridge.sessionArgs()).toEqual([
    "--backend",
    "rust",
    "--profile",
    "oxlint",
    "--squeal-bin",
    "/cli",
    "--common",
    `${root}/.git`,
  ]);
});

const { checkpoint } = await import("../../bench/paired-start.mjs" as string);
it.each(["ts", "rust"])(
  "times %s tests separately but still waits for coverage",
  async (backend) => {
    let now = 0;
    const calls: string[][] = [];
    const bridge = driver(
      { ...o, backend },
      root,
      env,
      async (_cmd: string, args: string[]) => {
        calls.push(args);
        if (args.includes("--all")) {
          now += 20;
          return {
            code: 0,
            ms: 20,
            stdout: "Checkpoint completed",
          };
        }
        const status = {
          revision: 0,
          daemon: { state: backend === "ts" ? "alive" : "absent" },
          testFilesListed: true,
          testFileCounts: { current: 500 },
          counts: { pending: 0 },
          code: {
            files: 501,
            pending: 0,
            unknown: 0,
            coverage: { waitingForRuns: 0, waitingForRecords: now < 1000 ? 5 : 0 },
          },
          lint: { files: 501, pending: 0, unknown: 0, stale: 0, failing: 0 },
        };
        return { code: 0, stdout: JSON.stringify(status) };
      },
      async () => ({
        server: "a".repeat(32),
        pid: 123,
        writers: {},
        ownerFailures: 0,
        cleanupFailures: 0,
        roots: [
          {
            worktree: idOf(root),
            registration: "b".repeat(32),
            phase: "active",
            trace: {},
            hostPids: [],
          },
        ],
      }),
    );
    const cell = {
      backend,
      files: 500,
      profile: "oxlint",
      phases: {},
      startup: [{ spawn: 0, publication: [0, 1], firstResult: [1, 2] }],
    };
    const ctx = { cell, roots: [root], bridge, now: () => now };
    await bridge.start(root, () => {});
    await checkpoint(ctx, async (ms: number) => {
      now += ms;
    });
    expect(calls[0]).toEqual(["start"]);
    expect(calls[1]).toEqual(["run", "--all", "--wait", "600000"]);
    expect(calls).toHaveLength(4);
    expect(cell.phases).toMatchObject({
      runAll: { code: 0, ms: 20 },
      analysisSettleMs: 1000,
      baselineSettledMs: 1020,
    });
  },
);

it("reads a failed daemon's counters for the report, though they prove nothing", async () => {
  const failed = { server: "a".repeat(32), ownerFailures: 1, roots: [], writers: { main: {} } };
  const bridge = driver(o, root, env, undefined, async () => failed);
  await expect(bridge.stats()).rejects.toThrow("daemon owner/cleanup failure");
  expect(await bridge.telemetry()).toBe(failed);
  expect(await driver({ ...o, backend: "ts" }, root, env).telemetry()).toBeNull();
});

it("starts a probe session with one hook and never ends it, which would stop a TS daemon", async () => {
  const calls: { argv: string[]; input: Record<string, string> }[] = [];
  const invoke = async (cmd: string, argv: string[], options: { input: string }) => {
    calls.push({ argv: [cmd, ...argv], input: JSON.parse(options.input) });
    const hookSpecificOutput = { additionalContext: "SQUEAL · ready" };
    return { code: 0, ms: 5, stderr: "", stdout: JSON.stringify({ hookSpecificOutput }) };
  };
  const start = await driver(o, root, env, invoke).sessionStart(root, "probe");
  expect(start).toEqual({ ms: 5, code: 0, stderr: "", text: "SQUEAL · ready" });
  expect(calls).toMatchObject([
    {
      argv: ["/cli", "hook", "claude-code", "session-start"],
      input: { session_id: "probe", hook_event_name: "SessionStart", cwd: root },
    },
  ]);
});
