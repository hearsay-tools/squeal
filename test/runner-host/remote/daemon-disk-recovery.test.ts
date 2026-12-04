import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import {
  createDaemonRemote,
  type DaemonRemote,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import type { DiskProbe } from "../../../src/core/runner-host/remote/disk-check.js";
import { DISK_RECHECK_MS } from "../../../src/core/runner-host/remote/disk-recheck.js";
import type { RemoteLaneRunner } from "../../../src/core/runner-host/remote/lane.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import {
  nextCheckOf,
  nextCheckText,
  REMOTE_SUMMARY_TOPIC,
} from "../../../src/core/runner-host/remote/summary.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import type { RunReport } from "../../../src/core/types/runner.js";
import { POLICY, REPORT } from "../fake-channel.js";
import { commandHooks, disk } from "./command-machine-fixture.js";
import { until } from "./lane-fixture.js";
import { fake, refOf, servedHosts, VERSION } from "./share-fixture.js";

/*
 * Row 026-59 (#330; spec 026 D8.3, D11, D12.1): a daemon's Vitest lane on a
 * `command` machine that sleeps on idle, its disk refused under
 * `whenLost: "not-run"`. The summary names the next disk check, no
 * reconnect comes before it, the check then measures again, and a disk that
 * recovered takes the runs, with the lane's recovery called. Nothing runs
 * here meanwhile. `squeal pools sleep` makes the next run measure at once.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-disk-recovery-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));
let n = 0;

function daemon(disks: readonly DiskProbe[]) {
  const dir = join(scratch, `d${++n}`);
  const root = join(dir, "repo");
  mkdirSync(join(root, "test"), { recursive: true });
  mkdirSync(join(dir, "remote"), { recursive: true });
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  writeFileSync(join(root, "test/a.test.ts"), "\n");
  execFileSync("git", ["init", "-q", root]);
  const real = realpathSync(root);
  const hooks = commandHooks(dir, {});
  const env = {
    XDG_CONFIG_HOME: join(dir, "xdg"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: process.env.PATH,
  };
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      repositories: {
        [real]: {
          provider: "command",
          providerConfig: hooks.providerConfig,
          runners: ["vitest"],
          diskCheck: { onSlowDisk: "refuse" },
          whenLost: "not-run",
        },
      },
    }),
  );
  let at = 1_000_000;
  const remoteRuns: number[] = [];
  const localRuns: number[] = [];
  const serve = servedHosts(real, join(dir, "remote"), () => async (files) => {
    remoteRuns.push(files.length);
    return { ...REPORT, completedFiles: [...files] };
  });
  let probes = 0;
  const notes: [string, string][] = [];
  let recovered = 0;
  const remote = createDaemonRemote({
    root: real,
    commonDir: join(real, ".git"),
    version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
    policy: () => DEFAULT_POLICY,
    note: (text, topic) => notes.push([topic, text]),
    lastNote: (topic) => notes.findLast(([t]) => t === topic)?.[1],
    log: () => {},
    env,
    now: () => at,
    onRecovered: () => recovered++,
    startHost: async (options) => {
      await options.diskCheck?.();
      return serve(options);
    },
    probeDisk: async () => disks[Math.min(++probes, disks.length) - 1] as DiskProbe,
  }) as DaemonRemote;
  const lane = remote.wrap({
    runner: "vitest",
    local: fake("vitest", async (files) => {
      localRuns.push(files.length);
      return { ...REPORT, completedFiles: [...files] };
    }),
    start: { options: { childEnv: {} }, policy: () => POLICY },
  }) as unknown as RemoteLaneRunner;
  onTestFinished(async () => {
    await lane.close();
    await remote.release();
  });
  const summary = () => notes.findLast(([t]) => t === REMOTE_SUMMARY_TOPIC)?.[1] ?? "";
  return {
    remote,
    lane,
    summary,
    calls: hooks.calls,
    probes: () => probes,
    recovered: () => recovered,
    remoteRuns,
    localRuns,
    start: at,
    to: (ms: number) => {
      at = 1_000_000 + ms;
    },
    run: (): Promise<RunReport> =>
      lane.run([refOf("vitest")], {
        runId: `r${++n}`,
        logDir: join(dir, `logs${n}`),
        timeoutMs: 60_000,
        background: true,
      }),
  };
}

const refused = (d: ReturnType<typeof daemon>) => / refused \(degraded disk/.test(d.summary());

describe("a disk refused under whenLost not-run (row 026-59, #330)", () => {
  it("names the next disk check, reconnects no sooner, then measures again and runs there once the disk recovered", async () => {
    const d = daemon([disk(40), disk(40), disk(0.4)]);
    void d.run();
    await until(() => refused(d));
    // The fresh replacement was slow too: one replacement, then kept until its recheck.
    expect(d.calls()).toEqual(["acquire", "release", "acquire"]);
    const due = d.start + DISK_RECHECK_MS;
    expect(d.lane.report()).toMatchObject({ state: "refused", nextCheckAt: due });
    expect(nextCheckOf(d.summary())).toEqual({ at: new Date(due).toISOString(), force: true });
    expect(d.summary()).toContain(
      `refused (degraded disk: 40 ms/sync, limit 10 ms); disk measured again at the first run or wait from ${new Date(due).toISOString()}, or at once after squeal pools sleep; `,
    );
    // Demand before the check: no reconnect, nothing runs here, the files stay not run.
    d.to(60_000);
    const early = await d.run();
    expect(early.completedFiles).toEqual([]);
    expect(early.failure).toMatch(
      /refused \(degraded disk: 40 ms\/sync.*not run here \(whenLost "not-run"\)/,
    );
    expect(d.probes()).toBe(2);
    // The check is due: the next run measures again, the disk recovered, and the run goes there.
    d.to(DISK_RECHECK_MS);
    void d.run();
    await until(() => d.lane.report().state === "ready");
    expect(d.probes()).toBe(3);
    expect(d.recovered()).toBe(1);
    const after = await d.run();
    expect(after.completedFiles).toEqual([refOf("vitest")]);
    expect(d.remoteRuns.length).toBeGreaterThan(0);
    expect(d.localRuns).toEqual([]);
    expect(nextCheckOf(d.summary())).toBeNull();
    expect(d.summary()).toMatch(/: awake;/);
  });

  it("measures at once at the next run after squeal pools sleep", async () => {
    const d = daemon([disk(40), disk(40), disk(0.4)]);
    void d.run();
    await until(() => refused(d));
    expect((await d.remote.sleepRemote()).kind).toBe("slept");
    d.to(60_000);
    void d.run();
    await until(() => d.lane.report().state === "ready");
    expect(d.probes()).toBe(3);
    expect(d.calls()).toEqual(["acquire", "release", "acquire", "sleep", "wake"]);
    expect(d.localRuns).toEqual([]);
  });

  it("keeps unrun files unknown, never run here, while the disk stays slow", async () => {
    const d = daemon([disk(40)]);
    void d.run();
    await until(() => refused(d));
    for (const minutes of [5, 10, 15]) {
      d.to(minutes * 60_000);
      const report = await d.run();
      expect(report.completedFiles).toEqual([]);
      expect(report.failure).toMatch(/not run here \(whenLost "not-run"\)/);
    }
    expect(d.localRuns).toEqual([]);
    expect(d.remoteRuns).toEqual([]);
    expect(d.lane.report().state).toBe("refused");
  });
});

describe("the next disk check a summary names (row 026-59, spec 026 D30.2)", () => {
  const AT = Date.UTC(2026, 11, 4, 10, 5);
  const ISO = new Date(AT).toISOString();
  const line = (check: string) =>
    `command cmd:lan-1: refused (slow disk); ${check}; background runs of vitest`;

  it("names squeal pools sleep, and reads it as a force", () => {
    expect(nextCheckText(AT, true)).toBe(
      `disk measured again at the first run or wait from ${ISO}, or at once after squeal pools sleep`,
    );
    expect(nextCheckOf(line(nextCheckText(AT, true)))).toEqual({ at: ISO, force: true });
    expect(nextCheckOf(line(nextCheckText(AT, false)))).toEqual({ at: ISO, force: false });
  });

  it("reads a line stored before the rename, naming squeal remote sleep, as a force", () => {
    const old = `disk measured again at the first run or wait from ${ISO}, or at once after squeal remote sleep`;
    expect(nextCheckOf(line(old))).toEqual({ at: ISO, force: true });
    expect(nextCheckOf(`command cmd:lan-1: refused (slow disk); ${old}`)).toEqual({
      at: ISO,
      force: true,
    });
  });
});
