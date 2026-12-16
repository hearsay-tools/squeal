import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const { driver } = await import("../../bench/bridge.mjs" as string);
const { idOf } = await import("../../bench/evidence.mjs" as string);
const plugin = join(import.meta.dirname, "../../plugins/claude-code");
const version = JSON.parse(readFileSync(join(plugin, "package.json"), "utf8")).version;
const o = {
  backend: "rust",
  plugin,
  "squeal-dev": "/dev-driver",
  "squeal-bin": "/cli",
  files: "500",
  profile: "oxlint",
};
const env = { HOME: "/fixture/home", PATH: "/bin", OTHER: "not shared" };
const root = "/fixture/main";
function fixture(v: string) {
  const clone = idOf(`${root}/.git`);
  const replies: Record<string, object> = {
    init: { clone },
    ensure: { server: "server" },
    ping: { server: "server", clone, version: v, lifecycle: "ready" },
    register: { registration: "reg" },
    "bench-run": { ok: true, total: 500, passed: 500, failed: 0, unknown: 0, timedOut: false },
    "bench-status": { revision: 0 },
    stats: { registrations: [{ registration: "reg", trace: {}, hostPids: [] }] },
    unregister: { registration: "reg" },
    shutdown: { drained: true, writers: {} },
  };
  const calls: string[][] = [];
  const invoke = async (cmd: string, argv: string[], options: { input?: string }) => {
    calls.push([cmd, ...argv]);
    if (argv[0] === "register") expect(options.input).toBe("HOME=/fixture/home\0PATH=/bin\0");
    return { code: 0, stdout: JSON.stringify(replies[argv[0] ?? ""]) };
  };
  return { bridge: driver(o, root, env, invoke), calls };
}
it("pins the private incarnation and drives the real contract without a public CLI fallback", async () => {
  const { bridge, calls } = fixture(version);
  await bridge.start(root, () => {});
  await bridge.full();
  await bridge.status(root);
  await bridge.stats();
  await bridge.stop([root]);
  const prefix = ["/dev-driver"];
  expect(calls).toEqual([
    [...prefix, "init", root],
    [...prefix, "ensure", root],
    [...prefix, "ping", root],
    [
      ...prefix,
      "register",
      root,
      "server",
      root,
      env.HOME,
      "/usr/bin/git",
      process.execPath,
      join(plugin, "dist/cli/squeal.mjs"),
    ],
    [...prefix, "bench-run", root, "server", root, "reg", "--all", "--wait"],
    [...prefix, "bench-status", root, "server", root, "reg", "--json", "--fresh"],
    [...prefix, "stats", root, "server"],
    [...prefix, "unregister", root, "server", root, "reg"],
    [...prefix, "shutdown", root, "server"],
  ]);
});
it("refuses a mismatched daemon before issuing any registration", async () => {
  const { bridge, calls } = fixture("wrong-version");
  await expect(bridge.start(root, () => {})).rejects.toThrow(/handshake/);
  expect(calls.map((c) => c[1])).toEqual(["init", "ensure", "ping"]);
});

const { checkpoint } = await import("../../bench/paired-start.mjs" as string);
it.each(["ts", "rust"])(
  "times %s tests separately but still waits for coverage",
  async (backend) => {
    let now = 0;
    const calls: string[][] = [];
    const bridge = driver({ ...o, backend }, root, env, async (_cmd: string, args: string[]) => {
      calls.push(args);
      if (args.includes("--all")) {
        now += 20;
        return {
          code: 0,
          ms: 20,
          stdout: JSON.stringify({
            ok: true,
            total: 500,
            passed: 500,
            failed: 0,
            unknown: 0,
            timedOut: false,
          }),
        };
      }
      const status = {
        revision: 0,
        daemon: { state: "alive" },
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
    });
    const cell = {
      files: 500,
      profile: "oxlint",
      phases: {},
      startup: [{ spawn: 0, publication: [0, 1], firstResult: [1, 2] }],
    };
    const ctx = { cell, roots: [root], bridge, now: () => now };
    await checkpoint(ctx, async (ms: number) => {
      now += ms;
    });
    expect(calls[0]?.slice(backend === "ts" ? 0 : 5)).toEqual(
      backend === "ts" ? ["run", "--all", "--wait", "600000"] : ["--all", "--wait"],
    );
    expect(calls).toHaveLength(3);
    expect(cell.phases).toMatchObject({
      runAll: { code: 0, ms: 20 },
      analysisSettleMs: 1000,
      baselineSettledMs: 1020,
    });
  },
);
