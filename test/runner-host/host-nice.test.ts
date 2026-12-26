import { spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { getPriority, tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { type RunningDaemon, startDaemon } from "../../src/core/daemon/daemon.js";
import { EscapedChildren } from "../../src/core/daemon/escaped.js";
import { childrenOf } from "../../src/core/daemon/terminate.js";
import { squealVersion } from "../../src/core/daemon/version.js";
import {
  channelOf,
  runnerHostSpawnSpec,
  spawnRunnerHost,
} from "../../src/core/runner-host/channel.js";
import type { DockerCli } from "../../src/core/runner-host/container/docker.js";
import {
  type ManagedContainer,
  openRunnerHostChannel,
} from "../../src/core/runner-host/container/manager.js";
import { createHostedNodeTest } from "../../src/core/runner-host/process-host.js";
import { startHostProxy } from "../../src/core/runner-host/proxy.js";
import { hostCommand } from "../../src/core/runner-host/remote/connect.js";
import { createHostedVitest, hostedOptions } from "../../src/core/runner-host/vitest-host.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { createFixtureRepo, SLOW, waitFor } from "../daemon/helpers.js";
import { runMissingConfig } from "../helpers/baseline.js";
import { SOURCE_LAUNCH } from "./process-helpers.js";

/** Reads the `nice` (field 19) of every thread in `/proc/<pid>/task/*\/stat`. */
function threadNices(pid: number): number[] {
  const tids = readdirSync(`/proc/${pid}/task`);
  return tids.map((tid) => {
    const stat = readFileSync(`/proc/${pid}/task/${tid}/stat`, "latin1");
    const fields = stat.slice(stat.lastIndexOf(")") + 2).split(" ");
    return Number(fields[16]);
  });
}

/** Runner host pids this process started for `root`. */
function hostPidsFor(root: string): number[] {
  return childrenOf(process.pid).filter((pid) => {
    try {
      const args = readFileSync(`/proc/${pid}/cmdline`, "latin1").split("\0");
      return args.includes("runner-host") && args.includes(root);
    } catch {
      return false;
    }
  });
}

const ionicePath =
  process.platform === "linux"
    ? spawnSync("sh", ["-c", "command -v ionice"], { encoding: "utf8" }).stdout.trim()
    : "";
const hasIonice =
  ionicePath.length > 0 && spawnSync(ionicePath, ["-p", String(process.pid)]).status === 0;

describe("runnerHostSpawnSpec: platform start paths (025-46)", () => {
  const launch = {
    execPath: "/usr/local/bin/node",
    execArgv: [],
    cli: "/app/squeal.mjs",
  };
  const root = "/tmp/worktree" as AbsolutePath;

  it("wraps with nice -n <delta> on macOS (darwin) and Linux", () => {
    for (const platform of ["darwin", "linux"] as const) {
      const spec = runnerHostSpawnSpec(
        { ...launch, nice: 10 },
        root,
        "vitest",
        { PATH: "/usr/bin:/bin" },
        { platform, currentNice: () => 0, findNice: () => "/usr/bin/nice" },
      );
      expect(spec.command).toBe("/usr/bin/nice");
      expect(spec.args.slice(0, 3)).toEqual(["-n", "10", launch.execPath]);
      expect(spec.args).toContain("runner-host");
      expect(spec.args.slice(-2)).toEqual(["--nice", "10"]);
      expect(spec.fallbackNice).toBe(0);
    }
  });

  it("computes relative delta on macOS when parent is already partially lowered", () => {
    const spec = runnerHostSpawnSpec(
      { ...launch, nice: 10 },
      root,
      "vitest",
      { PATH: "/usr/bin" },
      { platform: "darwin", currentNice: () => 4, findNice: () => "/usr/bin/nice" },
    );
    expect(spec.command).toBe("/usr/bin/nice");
    expect(spec.args.slice(0, 3)).toEqual(["-n", "6", launch.execPath]);
    expect(spec.fallbackNice).toBe(0);
  });

  it("never wraps or raises priority when parent is already at or above target nice", () => {
    const spec = runnerHostSpawnSpec(
      { ...launch, nice: 10 },
      root,
      "vitest",
      { PATH: "/usr/bin" },
      { platform: "darwin", currentNice: () => 12, findNice: () => "/usr/bin/nice" },
    );
    expect(spec.command).toBe(launch.execPath);
    expect(spec.fallbackNice).toBe(0);
  });

  it("uses no nice wrapper and reads no priority when nice is 0 (never raises a priority)", () => {
    for (const platform of ["darwin", "linux", "win32"] as const) {
      let checkedNice = false;
      let lookedUpBin = false;
      const spec = runnerHostSpawnSpec(
        { ...launch, nice: 0 },
        root,
        "vitest",
        { PATH: "/usr/bin" },
        {
          platform,
          currentNice: () => {
            checkedNice = true;
            return 15;
          },
          findNice: () => {
            lookedUpBin = true;
            return "/usr/bin/nice";
          },
        },
      );
      expect(checkedNice).toBe(false);
      expect(lookedUpBin).toBe(false);
      expect(spec.command).toBe(launch.execPath);
      expect(spec.args).not.toContain("--nice");
      expect(spec.fallbackNice).toBe(0);
    }
  });

  it("falls back to direct spawn with fallbackNice when nice is missing on PATH", () => {
    for (const platform of ["darwin", "linux"] as const) {
      const spec = runnerHostSpawnSpec(
        { ...launch, nice: 10 },
        root,
        "vitest",
        { PATH: "" },
        { platform, currentNice: () => 0, findNice: () => null },
      );
      expect(spec.command).toBe(launch.execPath);
      expect(spec.fallbackNice).toBe(10);
    }
  });

  it("uses fallbackNice on win32 without looking for POSIX nice", () => {
    let lookedUp = false;
    const spec = runnerHostSpawnSpec(
      { ...launch, nice: 10 },
      root,
      "vitest",
      {},
      {
        platform: "win32",
        currentNice: () => 0,
        findNice: () => {
          lookedUp = true;
          return "/usr/bin/nice";
        },
      },
    );
    expect(lookedUp).toBe(false);
    expect(spec.command).toBe(launch.execPath);
    expect(spec.fallbackNice).toBe(10);
  });
});

describe("remote and container host command lines (025-46)", () => {
  const places = { node: "/usr/bin/node", cache: "/var/cache" };

  it("ssh hostCommand wraps with nice -n and --nice for nice > 0 and adds neither at 0", () => {
    const atDefault = hostCommand(places, "0.1.0", "squeal.mjs", "/var/cache/tree", "vitest", 10);
    expect(atDefault).toContain("if command -v nice >/dev/null 2>&1; then exec nice -n 10 ");
    expect(atDefault).toContain("--tree --nice 10; else exec ");
    expect(atDefault).toMatch(/--tree --nice 10; fi$/);

    const atCustom = hostCommand(places, "0.1.0", "squeal.mjs", "/var/cache/tree", "vitest", 15);
    expect(atCustom).toContain("exec nice -n 15 ");
    expect(atCustom).toContain("--tree --nice 15; else exec ");
    expect(atCustom).toMatch(/--tree --nice 15; fi$/);

    const atZero = hostCommand(places, "0.1.0", "squeal.mjs", "/var/cache/tree", "vitest", 0);
    expect(atZero).toMatch(/^exec /);
    expect(atZero).toMatch(/--tree$/);
    expect(atZero).not.toContain("--nice");
    expect(atZero).not.toContain("nice -n");
  });

  it("container openRunnerHostChannel puts --nice 10 at default and adds neither --nice nor nice -n at 0", async () => {
    const argvs: string[][] = [];
    const cli = {
      spawnExec: (_id: string, argv: readonly string[]) => {
        argvs.push([...argv]);
        return spawn(process.execPath, ["-e", "process.exit(0)"], {
          stdio: ["pipe", "pipe", "pipe"],
        });
      },
    } as unknown as DockerCli;
    const container: ManagedContainer = {
      id: "c-1",
      name: "squeal-ct",
      imageId: "sha256:abc",
      target: "app",
      close: async () => {},
    };
    const chDefault = openRunnerHostChannel(container, {
      squealCliPath: "/bundle/squeal.mjs",
      worktreeRoot: "/worktree",
      runner: "vitest",
      nice: 10,
      cli,
    });
    const chCustom = openRunnerHostChannel(container, {
      squealCliPath: "/bundle/squeal.mjs",
      worktreeRoot: "/worktree",
      runner: "vitest",
      nice: 15,
      cli,
    });
    const chZero = openRunnerHostChannel(container, {
      squealCliPath: "/bundle/squeal.mjs",
      worktreeRoot: "/worktree",
      runner: "vitest",
      nice: 0,
      cli,
    });
    await Promise.all([chDefault.ended, chCustom.ended, chZero.ended]);
    expect(argvs[0]?.slice(-2)).toEqual(["--nice", "10"]);
    expect(argvs[1]?.slice(-2)).toEqual(["--nice", "15"]);
    expect(argvs[2]).not.toContain("--nice");
    expect(argvs[2]?.join(" ")).not.toContain("nice -n");
  });
});

describe.runIf(process.platform === "linux")(
  "spawnRunnerHost: Linux priority proofs (025-46)",
  SLOW,
  () => {
    it("falls back cleanly when nice is missing from PATH", async () => {
      const dir = mkdtempSync(join(tmpdir(), "squeal-host-no-nice-"));
      onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
      const base = getPriority();
      const target = base < 10 ? 10 : Math.min(19, base + 3);
      const cli = join(dir, "host.mjs");
      writeFileSync(
        cli,
        `import { getPriority } from "node:os";
setTimeout(() => process.stdout.write(String(getPriority())), 50);
`,
      );
      const channel = spawnRunnerHost(
        { execPath: process.execPath, execArgv: [], cli, nice: target },
        dir as AbsolutePath,
        "vitest",
        { PATH: "" },
      );
      let out = "";
      channel.output.on("data", (chunk: string) => {
        out += chunk;
      });
      expect(await channel.ended).toBe("code 0");
      expect(Number(out)).toBe(target);
    });

    it("keeps a host at the parent's lowered priority when nice is 0 (never raises)", async () => {
      const dir = mkdtempSync(join(tmpdir(), "squeal-host-nice-zero-"));
      onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
      const base = getPriority();
      const parentTarget = Math.min(19, base + 4);
      const delta = parentTarget - base;
      const cli = join(dir, "host.mjs");
      writeFileSync(
        cli,
        `import { getPriority } from "node:os";
process.stdout.write(String(getPriority()));
`,
      );
      const parentScript = `import { spawnRunnerHost } from ${JSON.stringify(join(process.cwd(), "src/core/runner-host/channel.ts"))};
const ch = spawnRunnerHost({ execPath: process.execPath, execArgv: [], cli: ${JSON.stringify(cli)}, nice: 0 }, ${JSON.stringify(dir)}, "vitest");
let out = "";
ch.output.on("data", (c) => { out += c; });
await ch.ended;
process.stdout.write(JSON.stringify({ parent: (await import("node:os")).getPriority(), host: Number(out) }));
`;
      const run = spawnSync(
        "nice",
        ["-n", String(delta), process.execPath, "--import", "tsx", "-e", parentScript],
        { encoding: "utf8" },
      );
      expect(run.status, run.stderr).toBe(0);
      expect(JSON.parse(run.stdout)).toEqual({ parent: parentTarget, host: parentTarget });
    });

    it("keeps every thread of host, Vitest fork, fork's child, later thread, and late fork at target nice", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-vitest-nice-"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      const base = getPriority();
      const target = base < 10 ? 10 : Math.min(19, base + 3);
      const readHelper = `const readNices = (pid) => readdirSync("/proc/" + pid + "/task").map((tid) => {
  const s = readFileSync("/proc/" + pid + "/task/" + tid + "/stat", "latin1");
  return Number(s.slice(s.lastIndexOf(")") + 2).split(" ")[16]);
});`;
      const firstFile = `import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { Worker } from "node:worker_threads";
import { expect, it } from "vitest";
${readHelper}
it("records fork, later thread, and child nices", async () => {
  const forkBefore = readNices(process.pid);
  const w = new Worker("setTimeout(() => {}, 5000)", { eval: true });
  await new Promise((r) => w.once("online", r));
  const forkWithWorker = readNices(process.pid);
  await w.terminate();
  const childScript = 'const { readdirSync, readFileSync } = require("node:fs"); ' +
    'const n = readdirSync("/proc/" + process.pid + "/task").map(t => Number(readFileSync("/proc/" + process.pid + "/task/" + t + "/stat", "latin1").slice(readFileSync("/proc/" + process.pid + "/task/" + t + "/stat", "latin1").lastIndexOf(")") + 2).split(" ")[16])); ' +
    'process.stdout.write(JSON.stringify(n));';
  const child = spawnSync(process.execPath, ["-e", childScript], { encoding: "utf8" });
  writeFileSync(${JSON.stringify(join(outDir, "first.json"))}, JSON.stringify({
    forkBefore,
    forkWithWorker,
    childNices: JSON.parse(child.stdout),
  }));
  expect(child.status).toBe(0);
});
`;
      const lateFile = `import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
${readHelper}
it("records late fork nices", () => {
  writeFileSync(${JSON.stringify(join(outDir, "late.json"))}, JSON.stringify({
    lateNices: readNices(process.pid),
  }));
  expect(true).toBe(true);
});
`;
      const ioFile = `import { execFileSync, spawnSync } from "node:child_process";
import { readdirSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
it("records idle io class on low run", () => {
  const tids = readdirSync("/proc/" + process.pid + "/task");
  const forkIo = tids.map((tid) => execFileSync("ionice", ["-p", tid], { encoding: "utf8" }).trim());
  const childIo = spawnSync("ionice", [], { encoding: "utf8" }).stdout.trim();
  writeFileSync(${JSON.stringify(join(outDir, "io.json"))}, JSON.stringify({ forkIo, childIo }));
  expect(true).toBe(true);
});
`;
      const ioLateFile = `import { execFileSync } from "node:child_process";
import { readdirSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
it("records idle io class on late fork of low run", async () => {
  await new Promise((r) => setTimeout(r, 150));
  const tids = readdirSync("/proc/" + process.pid + "/task");
  const forkIo = tids.map((tid) => execFileSync("ionice", ["-p", tid], { encoding: "utf8" }).trim());
  writeFileSync(${JSON.stringify(join(outDir, "io-late.json"))}, JSON.stringify({ forkIo }));
  expect(true).toBe(true);
});
`;
      const repo = createFixtureRepo({
        files: {
          "vitest.config.ts": `import { defineConfig } from "vitest/config";
export default defineConfig({ test: { pool: "forks" } });
`,
          "test/first.test.ts": firstFile,
          "test/late.test.ts": lateFile,
          "test/io.test.ts": ioFile,
          "test/io-late.test.ts": ioLateFile,
        },
      });
      onTestFinished(repo.cleanup);
      const children = new EscapedChildren();
      const adapter = await createHostedVitest(
        { ...SOURCE_LAUNCH, nice: target },
        squealVersion(),
        {
          root: repo.root,
          childEnv: children.envFor("vitest"),
        },
      );
      onTestFinished(async () => {
        await adapter.close();
      });
      const hostPids = hostPidsFor(repo.root);
      expect(hostPids).toHaveLength(1);
      const hostNices = threadNices(hostPids[0] as number);
      expect(hostNices.length).toBeGreaterThan(1);
      expect(hostNices.every((n) => n === target)).toBe(true);

      const files = await adapter.testFiles();
      const first = files.find((f) => f.path === "test/first.test.ts");
      const late = files.find((f) => f.path === "test/late.test.ts");
      const io = files.find((f) => f.path === "test/io.test.ts");
      const ioLate = files.find((f) => f.path === "test/io-late.test.ts");
      if (!first || !late || !io || !ioLate) throw new Error("missing fixture test files");

      const r1 = await adapter.run([first], {
        runId: "r1",
        logDir: outDir as AbsolutePath,
        timeoutMs: null,
        lane: "vitest",
        childEnv: children.envFor("vitest"),
      });
      expect(r1.end).toBe("completed");
      const firstData = JSON.parse(readFileSync(join(outDir, "first.json"), "utf8")) as {
        forkBefore: number[];
        forkWithWorker: number[];
        childNices: number[];
      };
      expect(firstData.forkBefore.length).toBeGreaterThan(1);
      expect(firstData.forkWithWorker.length).toBeGreaterThan(firstData.forkBefore.length);
      expect(firstData.childNices.length).toBeGreaterThan(1);
      expect(firstData.forkBefore.every((n) => n === target)).toBe(true);
      expect(firstData.forkWithWorker.every((n) => n === target)).toBe(true);
      expect(firstData.childNices.every((n) => n === target)).toBe(true);

      // A fork started late in the host's life also inherits the host's niceness.
      await sleep(300);
      const r2 = await adapter.run([late], {
        runId: "r2",
        logDir: outDir as AbsolutePath,
        timeoutMs: null,
        lane: "vitest",
        childEnv: children.envFor("vitest"),
      });
      expect(r2.end).toBe("completed");
      const lateData = JSON.parse(readFileSync(join(outDir, "late.json"), "utf8")) as {
        lateNices: number[];
      };
      expect(lateData.lateNices.length).toBeGreaterThan(1);
      expect(lateData.lateNices.every((n) => n === target)).toBe(true);

      if (hasIonice) {
        // "a low run's forks are all at ionice class 3": after earlier normal runs on the same
        // host, and with workers: 1 so the second file forks late inside the low run.
        const r3 = await adapter.run([io, ioLate], {
          runId: "r3",
          logDir: outDir as AbsolutePath,
          timeoutMs: null,
          workers: 1,
          lane: "slow:vitest",
          priority: "low",
          childEnv: children.envFor("slow:vitest"),
        });
        expect(r3.end).toBe("completed");
        const ioData = JSON.parse(readFileSync(join(outDir, "io.json"), "utf8")) as {
          forkIo: string[];
          childIo: string;
        };
        const ioLateData = JSON.parse(readFileSync(join(outDir, "io-late.json"), "utf8")) as {
          forkIo: string[];
        };
        expect(ioData.forkIo.length).toBeGreaterThan(0);
        expect(ioData.forkIo.every((c) => c === "idle")).toBe(true);
        expect(ioData.childIo).toBe("idle");
        expect(ioLateData.forkIo.length).toBeGreaterThan(0);
        expect(ioLateData.forkIo.every((c) => c === "idle")).toBe(true);
      }
    });

    it.runIf(hasIonice)("a low Vitest group gets its own host", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-low-vitest-host-"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      // Renamed into place: the wait below looks only for the name.
      const recordTest = (name: string) => `import { execFileSync } from "node:child_process";
import { renameSync, writeFileSync } from "node:fs";
import { it } from "vitest";
it("records host ppid and io", () => {
  const io = execFileSync("ionice", ["-p", String(process.pid)], { encoding: "utf8" }).trim();
  const out = ${JSON.stringify(join(outDir, `${name}.json`))};
  writeFileSync(out + ".part", JSON.stringify({ ppid: process.ppid, io }));
  renameSync(out + ".part", out);
});
`;
      const repo = createFixtureRepo({
        files: {
          "squeal.config.json": runMissingConfig(
            JSON.stringify({
              checks: [
                {
                  name: "low-group",
                  runner: "vitest",
                  tests: ["test/low.test.ts"],
                  at: "edit",
                  limits: { priority: "low" },
                },
              ],
            }),
          ),
          "test/fast.test.ts": recordTest("fast"),
          "test/low.test.ts": recordTest("low"),
        },
      });
      onTestFinished(repo.cleanup);
      let running: RunningDaemon | null = null;
      onTestFinished(async () => {
        await running?.stop("stop-requested");
      });
      const daemon = await startDaemon({
        root: repo.root,
        env: repo.env,
        log: () => {},
        timings: { checkMs: 50 },
        runnerHost: SOURCE_LAUNCH,
      });
      if ("reason" in daemon) throw new Error(daemon.message);
      running = daemon;
      await daemon.ready;
      await waitFor(
        () => existsSync(join(outDir, "fast.json")) && existsSync(join(outDir, "low.json")),
        90_000,
        "fast and low group runs",
      );
      const fast = JSON.parse(readFileSync(join(outDir, "fast.json"), "utf8")) as {
        ppid: number;
        io: string;
      };
      const low = JSON.parse(readFileSync(join(outDir, "low.json"), "utf8")) as {
        ppid: number;
        io: string;
      };
      expect(low.ppid).not.toBe(fast.ppid);
      expect(low.io).toBe("idle");
      expect(fast.io).not.toBe("idle");
      await daemon.stop("stop-requested");
      running = null;
    });

    it.runIf(hasIonice)(
      "a normal node:test run beside a low one on one host gets no ionice",
      async () => {
        const outDir = mkdtempSync(join(tmpdir(), "squeal-nt-ionice-"));
        onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
        const lowReady = join(outDir, "low.ready");
        const normalDone = join(outDir, "normal.done");
        writeFileSync(
          join(outDir, "low.test.mjs"),
          `import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, writeFileSync } from "node:fs";
import { test } from "node:test";
test("low holds while normal runs", async () => {
  const own = execFileSync("ionice", ["-p", String(process.pid)], { encoding: "utf8" }).trim();
  const child = spawnSync("ionice", [], { encoding: "utf8" }).stdout.trim();
  writeFileSync(${JSON.stringify(lowReady)}, JSON.stringify({ own, child }));
  for (let i = 0; i < 400 && !existsSync(${JSON.stringify(normalDone)}); i++) {
    await new Promise((r) => setTimeout(r, 25));
  }
});
`,
        );
        writeFileSync(
          join(outDir, "normal.test.mjs"),
          `import { execFileSync, spawnSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { test } from "node:test";
test("normal runs beside low", () => {
  const own = execFileSync("ionice", ["-p", String(process.pid)], { encoding: "utf8" }).trim();
  const child = spawnSync("ionice", [], { encoding: "utf8" }).stdout.trim();
  writeFileSync(${JSON.stringify(normalDone)}, JSON.stringify({ own, child }));
});
`,
        );
        const adapter = await createHostedNodeTest(
          { launch: SOURCE_LAUNCH, version: squealVersion() },
          { name: "unit", include: ["*.test.mjs"], argv: [], env: {} },
          { root: outDir as AbsolutePath },
        );
        onTestFinished(async () => {
          await adapter.close();
        });
        const files = await adapter.testFiles();
        const lowFile = files.find((f) => f.path === "low.test.mjs");
        const normalFile = files.find((f) => f.path === "normal.test.mjs");
        if (!lowFile || !normalFile) throw new Error("missing node:test files");

        const lowRun = adapter.run([lowFile], {
          runId: "nt-low",
          logDir: join(outDir, "logs-low") as AbsolutePath,
          timeoutMs: null,
          lane: "slow:node-test",
          priority: "low",
        });
        await waitFor(() => existsSync(lowReady), 30_000, "low node:test started");
        const normalRun = adapter.run([normalFile], {
          runId: "nt-normal",
          logDir: join(outDir, "logs-normal") as AbsolutePath,
          timeoutMs: null,
          lane: "node-test",
          priority: "normal",
        });
        const [rLow, rNormal] = await Promise.all([lowRun, normalRun]);
        expect(rLow.end).toBe("completed");
        expect(rNormal.end).toBe("completed");
        expect(JSON.parse(readFileSync(lowReady, "utf8"))).toEqual({ own: "idle", child: "idle" });
        const normalIo = JSON.parse(readFileSync(normalDone, "utf8")) as {
          own: string;
          child: string;
        };
        expect(normalIo.own).not.toBe("idle");
        expect(normalIo.child).not.toBe("idle");
      },
    );

    it("passes --nice 0 to a hosted node:test runner so lowerProcess leaves priorities alone", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-nt-nice-"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      const base = getPriority();
      writeFileSync(
        join(outDir, "a.test.mjs"),
        `import { writeFileSync } from "node:fs";
import { getPriority } from "node:os";
import { test } from "node:test";
test("records nice", () => {
  writeFileSync(${JSON.stringify(join(outDir, "nice.txt"))}, String(getPriority()));
});
`,
      );
      const adapter = await createHostedNodeTest(
        { launch: { ...SOURCE_LAUNCH, nice: 0 }, version: squealVersion() },
        { name: "unit", include: ["*.test.mjs"], argv: [], env: {} },
        { root: outDir as AbsolutePath },
      );
      onTestFinished(async () => {
        await adapter.close();
      });
      const files = await adapter.testFiles();
      const report = await adapter.run(files, {
        runId: "nt-1",
        logDir: outDir as AbsolutePath,
        timeoutMs: null,
      });
      expect(report.end).toBe("completed");
      expect(Number(readFileSync(join(outDir, "nice.txt"), "utf8"))).toBe(base);
    });

    it("reads runner.nice at daemon start and applies a changed value at the next daemon start", async () => {
      const base = getPriority();
      const niceA = base < 10 ? 12 : Math.min(18, base + 2);
      const niceB = Math.min(19, niceA + 1);
      const outDir = mkdtempSync(join(tmpdir(), "squeal-daemon-nice-"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      const probeTest = (n: number) => `import { writeFileSync } from "node:fs";
import { getPriority } from "node:os";
import { it } from "vitest";
it("records nice", () => {
  writeFileSync(${JSON.stringify(join(outDir, `run-${n}.txt`))}, String(getPriority()));
});
`;
      const repo = createFixtureRepo({
        files: {
          "squeal.config.json": runMissingConfig(JSON.stringify({ runner: { nice: niceA } })),
          "test/probe.test.ts": probeTest(1),
        },
      });
      onTestFinished(repo.cleanup);
      let running: RunningDaemon | null = null;
      onTestFinished(async () => {
        await running?.stop("stop-requested");
      });

      const d1 = await startDaemon({
        root: repo.root,
        env: repo.env,
        log: () => {},
        timings: { checkMs: 50 },
        runnerHost: SOURCE_LAUNCH,
      });
      if ("reason" in d1) throw new Error(d1.message);
      running = d1;
      await d1.ready;
      await waitFor(() => existsSync(join(outDir, "run-1.txt")), 90_000, "first daemon run");
      expect(Number(readFileSync(join(outDir, "run-1.txt"), "utf8"))).toBe(niceA);

      // Edit runner.nice while daemon 1 is running and force its host to restart: niceA still holds.
      writeFileSync(
        join(repo.root, "squeal.config.json"),
        runMissingConfig(JSON.stringify({ runner: { nice: niceB } })),
      );
      for (const pid of hostPidsFor(repo.root)) process.kill(pid, "SIGKILL");
      await sleep(300);
      writeFileSync(join(repo.root, "test/probe.test.ts"), probeTest(2));
      await waitFor(() => existsSync(join(outDir, "run-2.txt")), 90_000, "second run on daemon 1");
      expect(Number(readFileSync(join(outDir, "run-2.txt"), "utf8"))).toBe(niceA);

      await d1.stop("stop-requested");
      running = null;

      // Next daemon start picks up niceB.
      writeFileSync(join(repo.root, "test/probe.test.ts"), probeTest(3));
      const d2 = await startDaemon({
        root: repo.root,
        env: repo.env,
        log: () => {},
        timings: { checkMs: 50 },
        runnerHost: SOURCE_LAUNCH,
      });
      if ("reason" in d2) throw new Error(d2.message);
      running = d2;
      await d2.ready;
      await waitFor(() => existsSync(join(outDir, "run-3.txt")), 90_000, "first run on daemon 2");
      expect(Number(readFileSync(join(outDir, "run-3.txt"), "utf8"))).toBe(niceB);

      await d2.stop("stop-requested");
      running = null;
    });

    it("a runner host given --nice and started at 0 runs its Vitest forks at 10", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-direct-host-nice-"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      const base = getPriority();
      const target = base < 10 ? 10 : Math.min(19, base + 3);
      const repo = createFixtureRepo({
        files: {
          "vitest.config.ts": `import { defineConfig } from "vitest/config";
export default defineConfig({ test: { pool: "forks" } });
`,
          "test/fork.test.ts": `import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { expect, it } from "vitest";
const readNices = (pid) => readdirSync("/proc/" + pid + "/task").map((tid) => {
  const s = readFileSync("/proc/" + pid + "/task/" + tid + "/stat", "latin1");
  return Number(s.slice(s.lastIndexOf(")") + 2).split(" ")[16]);
});
it("records fork and child thread nices", () => {
  const child = spawnSync(
    process.execPath,
    [
      "-e",
      'const fs = require("node:fs"); const n = fs.readdirSync("/proc/" + process.pid + "/task").map(t => { const s = fs.readFileSync("/proc/" + process.pid + "/task/" + t + "/stat", "latin1"); return Number(s.slice(s.lastIndexOf(")") + 2).split(" ")[16]); }); process.stdout.write(JSON.stringify(n));',
    ],
    { encoding: "utf8" },
  );
  writeFileSync(${JSON.stringify(join(outDir, "fork.json"))}, JSON.stringify({
    forkNices: readNices(process.pid),
    childNices: JSON.parse(child.stdout),
  }));
  expect(child.status).toBe(0);
});
`,
        },
      });
      onTestFinished(repo.cleanup);
      // Spawn runner-host directly without a `nice -n` wrapper, as ssh / docker exec do.
      const child = spawn(
        SOURCE_LAUNCH.execPath,
        [
          ...SOURCE_LAUNCH.execArgv,
          SOURCE_LAUNCH.cli,
          "runner-host",
          repo.root,
          "--runner",
          "vitest",
          "--nice",
          String(target),
        ],
        { stdio: ["pipe", "pipe", "pipe"] },
      );
      const adapter = await startHostProxy({
        channel: channelOf(child),
        runner: "vitest",
        version: squealVersion(),
        ...hostedOptions({ root: repo.root }),
      });
      onTestFinished(async () => {
        await adapter.close();
      });
      // The host lowered its own main thread before starting Vitest.
      expect(getPriority(child.pid)).toBe(target);
      const files = await adapter.testFiles();
      const report = await adapter.run(files, {
        runId: "direct-1",
        logDir: outDir as AbsolutePath,
        timeoutMs: null,
        lane: "vitest",
      });
      expect(report.end).toBe("completed");
      const data = JSON.parse(readFileSync(join(outDir, "fork.json"), "utf8")) as {
        forkNices: number[];
        childNices: number[];
      };
      expect(data.forkNices.length).toBeGreaterThan(1);
      expect(data.childNices.length).toBeGreaterThan(1);
      expect(data.forkNices.every((n) => n === target)).toBe(true);
      expect(data.childNices.every((n) => n === target)).toBe(true);
    });

    it("a runner host started as a remote or container host has every thread at runner.nice", async () => {
      const repo = createFixtureRepo({
        files: {
          "vitest.config.ts": `import { defineConfig } from "vitest/config";
export default defineConfig({ test: { pool: "forks" } });
`,
          "test/ok.test.ts": `import { expect, it } from "vitest";
it("ok", () => { expect(true).toBe(true); });
`,
        },
      });
      onTestFinished(repo.cleanup);
      const base = getPriority();
      const target = base < 10 ? 10 : Math.min(19, base + 3);
      // Container-style direct start: no `nice -n` wrapper, only `--nice <target>`.
      const child = spawn(
        SOURCE_LAUNCH.execPath,
        [
          ...SOURCE_LAUNCH.execArgv,
          SOURCE_LAUNCH.cli,
          "runner-host",
          repo.root,
          "--runner",
          "vitest",
          "--nice",
          String(target),
        ],
        { stdio: ["pipe", "pipe", "pipe"] },
      );
      const adapter = await startHostProxy({
        channel: channelOf(child),
        runner: "vitest",
        version: squealVersion(),
        ...hostedOptions({ root: repo.root }),
      });
      onTestFinished(async () => {
        await adapter.close();
      });
      await sleep(500);
      expect(child.exitCode).toBeNull();
      expect(child.pid).toBeDefined();
      const hostNices = threadNices(child.pid as number);
      expect(hostNices.length).toBeGreaterThan(1);
      expect(hostNices.every((n) => n === target)).toBe(true);
    });

    it("an unreadable PATH directory before /usr/bin does not stop the runner host", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-unreadable-path-"));
      const blocked = join(outDir, "inaccessible");
      mkdirSync(blocked);
      chmodSync(blocked, 0o000);
      onTestFinished(() => {
        chmodSync(blocked, 0o700);
        rmSync(outDir, { recursive: true, force: true });
      });
      writeFileSync(
        join(outDir, "probe.test.mjs"),
        `import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { test } from "node:test";
test("records io class", () => {
  const bin = ${JSON.stringify(ionicePath)};
  const io = bin ? execFileSync(bin, ["-p", String(process.pid)], { encoding: "utf8" }).trim() : "";
  writeFileSync(process.env.OUT_FILE, io);
});
`,
      );
      const adapter = await createHostedNodeTest(
        {
          launch: SOURCE_LAUNCH,
          version: squealVersion(),
          env: { ...process.env, PATH: `${blocked}:/usr/bin:/bin` },
        },
        { name: "unit", node: process.execPath, include: ["*.test.mjs"], argv: [], env: {} },
        { root: outDir as AbsolutePath },
      );
      onTestFinished(async () => {
        await adapter.close();
      });
      const files = await adapter.testFiles();
      const normalOut = join(outDir, "normal.txt");
      const rNormal = await adapter.run(files, {
        runId: "path-normal",
        logDir: join(outDir, "logs-normal") as AbsolutePath,
        timeoutMs: null,
        lane: "node-test",
        priority: "normal",
        childEnv: { OUT_FILE: normalOut },
      });
      expect(rNormal.end).toBe("completed");
      expect(rNormal.results[0]?.outcome).toBe("pass");
      const lowOut = join(outDir, "low.txt");
      const rLow = await adapter.run(files, {
        runId: "path-low",
        logDir: join(outDir, "logs-low") as AbsolutePath,
        timeoutMs: null,
        lane: "slow:node-test",
        priority: "low",
        childEnv: { OUT_FILE: lowOut },
      });
      expect(rLow.end).toBe("completed");
      expect(rLow.results[0]?.outcome).toBe("pass");
      if (hasIonice) {
        expect(readFileSync(normalOut, "utf8")).not.toBe("idle");
        expect(readFileSync(lowOut, "utf8")).toBe("idle");
      }
    });

    it("a looping ionice symlink in PATH does not stop the runner host", async () => {
      const outDir = mkdtempSync(join(tmpdir(), "squeal-loop-path-"));
      const loopDir = join(outDir, "loop-bin");
      mkdirSync(loopDir);
      symlinkSync("ionice", join(loopDir, "ionice"));
      onTestFinished(() => rmSync(outDir, { recursive: true, force: true }));
      writeFileSync(
        join(outDir, "probe.test.mjs"),
        `import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { test } from "node:test";
test("records io class", () => {
  const bin = ${JSON.stringify(ionicePath)};
  const io = bin ? execFileSync(bin, ["-p", String(process.pid)], { encoding: "utf8" }).trim() : "";
  writeFileSync(process.env.OUT_FILE, io);
});
`,
      );
      const adapter = await createHostedNodeTest(
        {
          launch: SOURCE_LAUNCH,
          version: squealVersion(),
          env: { ...process.env, PATH: `${loopDir}:/usr/bin:/bin` },
        },
        { name: "unit", node: process.execPath, include: ["*.test.mjs"], argv: [], env: {} },
        { root: outDir as AbsolutePath },
      );
      onTestFinished(async () => {
        await adapter.close();
      });
      const files = await adapter.testFiles();
      const normalOut = join(outDir, "normal.txt");
      const rNormal = await adapter.run(files, {
        runId: "loop-normal",
        logDir: join(outDir, "logs-normal") as AbsolutePath,
        timeoutMs: null,
        lane: "node-test",
        priority: "normal",
        childEnv: { OUT_FILE: normalOut },
      });
      expect(rNormal.end).toBe("completed");
      expect(rNormal.results[0]?.outcome).toBe("pass");
      const lowOut = join(outDir, "low.txt");
      const rLow = await adapter.run(files, {
        runId: "loop-low",
        logDir: join(outDir, "logs-low") as AbsolutePath,
        timeoutMs: null,
        lane: "slow:node-test",
        priority: "low",
        childEnv: { OUT_FILE: lowOut },
      });
      expect(rLow.end).toBe("completed");
      expect(rLow.results[0]?.outcome).toBe("pass");
      if (hasIonice) {
        expect(readFileSync(normalOut, "utf8")).not.toBe("idle");
        expect(readFileSync(lowOut, "utf8")).toBe("idle");
      }
    });
  },
);
