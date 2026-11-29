import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { createCompositeRunner } from "../../../src/core/daemon/composite-runner.js";
import {
  createDaemonRemote,
  type DaemonRemote,
  DORMANT_TEXT,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import {
  type RemoteRunner,
  remoteSettingsPath,
} from "../../../src/core/runner-host/remote/settings.js";
import { REMOTE_SUMMARY_TOPIC } from "../../../src/core/runner-host/remote/summary.js";
import { RunnerGate } from "../../../src/core/scheduler/runner-gate.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { POLICY, REPORT } from "../fake-channel.js";
import { until } from "./lane-fixture.js";
import { fakeSshAt, type MockApi, mockAgent37Api } from "./providers/agent37-api-mock.js";
import { fake, servedHosts, VERSION } from "./share-fixture.js";

/*
 * Spec 026 D14 (row 026-44): an `agent37` lane starts `on-demand` by
 * default. Made at the daemon's start, it calls no provider API, starts no
 * remote host and says it is dormant; the wake connects the lanes once.
 * `start: "eager"` connects at once as before, and a lane that leaves a
 * runner the policy uses to local hosts starts eager and names that runner.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-daemon-lane-dormant-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;

interface Setup {
  readonly api: MockApi;
  readonly remote: DaemonRemote;
  readonly started: string[];
  readonly notes: string[];
  readonly summaries: string[];
  readonly runner: RunnerAdapter;
}

async function setup(
  entry: Record<string, unknown>,
  policy: Policy = DEFAULT_POLICY,
  wrapped: RemoteRunner = "vitest",
) {
  const dir = join(scratch, `s${++n}`);
  const root = join(dir, "repo");
  mkdirSync(join(root, "src"), { recursive: true });
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  writeFileSync(join(root, "src/a.ts"), "export const a = 1;\n");
  execFileSync("git", ["init", "-q", root]);
  const real = realpathSync(root);
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const ssh = fakeSshAt(dir);
  const node = join(ssh.bin, "remote-node");
  writeFileSync(node, `#!/bin/sh\necho ${process.version}\n`, { mode: 0o755 });
  const env = {
    XDG_CONFIG_HOME: join(dir, "xdg"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: `${ssh.bin}:${process.env.PATH}`,
    AGENT37_API_KEY: "sk_test_dormant_key_7a2c",
  };
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      repositories: {
        [real]: {
          provider: "agent37",
          providerConfig: {
            apiBaseUrl: api.url,
            node,
            cache: ".squeal-remote",
            bootstrap: "tree-sync",
          },
          runners: ["vitest"],
          ...entry,
        },
      },
    }),
  );
  const remoteRoot = join(dir, "remote", "root");
  mkdirSync(remoteRoot, { recursive: true });
  const started: string[] = [];
  const serve = servedHosts(
    real,
    remoteRoot,
    () => async (files) => ({ ...REPORT, completedFiles: [...files] }),
    [],
  );
  const notes: string[] = [];
  const summaries: string[] = [];
  const remote = createDaemonRemote({
    root: real,
    commonDir: join(real, ".git"),
    version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
    policy: () => policy,
    note: (text, topic) => (topic === REMOTE_SUMMARY_TOPIC ? summaries : notes).push(text),
    lastNote: () => undefined,
    log: () => {},
    env,
    startHost: async (options) => {
      started.push(options.runner);
      return serve(options);
    },
  }) as DaemonRemote;
  expect(remote).not.toBeNull();
  const runner = remote.wrap({
    runner: wrapped,
    local: fake(wrapped, async (files) => ({ ...REPORT, completedFiles: [...files] })),
    start: { options: { childEnv: {} }, policy: () => POLICY },
  });
  onTestFinished(async () => {
    await runner.close();
    await remote.release();
  });
  return { api, remote, started, notes, summaries, runner } satisfies Setup;
}

describe("a dormant agent37 start (spec 026 D14)", { timeout: 30_000 }, () => {
  it("calls no API and starts no host until the wake, which connects once", async () => {
    const s = await setup({});
    await sleep(300);
    expect(s.remote.dormancy.dormant()).toBe(true);
    expect(s.api.calls, "no provider call while dormant").toEqual([]);
    expect(s.started, "no remote host while dormant").toEqual([]);
    expect(s.notes).toContain(`remote agent37: ${DORMANT_TEXT}`);
    expect(s.summaries.at(-1)).toBe(`agent37 ${DORMANT_TEXT}`);

    s.remote.dormancy.wake();
    s.remote.dormancy.wake();
    expect(s.remote.dormancy.dormant()).toBe(false);
    await until(() => s.started.length === 1);
    const creates = s.api.calls.filter((c) => c.method === "POST" && c.path === "/v1/instances");
    expect(creates, "one acquire").toHaveLength(1);
    expect(s.notes).toContain("remote agent37: woken for test work");
    expect(s.summaries.at(-1)).not.toContain("dormant");
  });

  it("a Jest member behind the daemon's gate makes no keying call and no provider call while dormant (D24)", async () => {
    const entry = { runners: ["vitest", "jest"], planning: "remote" };
    const s = await setup(entry, DEFAULT_POLICY, "jest");
    expect(s.remote.dormancy.dormant()).toBe(true);
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote(s.remote);
    const composite = createCompositeRunner([s.runner], [], gate);
    await composite.environment();
    await composite.testFiles();
    await composite.affected(["src/a.ts"]);
    await composite.invalidate([{ path: "src/a.ts", kind: "change" }]);
    await sleep(300);
    expect(s.api.calls, "no provider call while dormant").toEqual([]);
    expect(s.started, "no remote host while dormant").toEqual([]);

    gate.wakeRemote();
    await composite.testFiles();
    await until(() => s.started.includes("jest"));
  });

  it('connects at once with start: "eager"', async () => {
    const s = await setup({ start: "eager" });
    expect(s.remote.dormancy.dormant()).toBe(false);
    await until(() => s.started.length === 1);
  });

  it("starts eager when the policy uses a runner the lane leaves here, and names it", async () => {
    const policy: Policy = {
      ...DEFAULT_POLICY,
      nodeTest: [{ name: "nt", argv: [], env: {}, include: ["nt/**/*.test.mjs"] }],
    };
    const s = await setup({}, policy);
    expect(s.remote.dormancy.dormant()).toBe(false);
    expect(s.remote.dormancy.keptEagerBy()).toBe("node-test");
    expect(s.notes.at(0)).toMatch(/\(started at once: node-test runs here, not on the remote\)$/);
  });
});
