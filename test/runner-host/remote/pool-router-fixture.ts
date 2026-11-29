import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { onTestFinished } from "vitest";
import { RemoteRefusal } from "../../../src/core/runner-host/remote/connect.js";
import {
  createDaemonRemote,
  type DaemonRemote,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import type { MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import {
  type RemoteRunner,
  remoteSettingsPath,
} from "../../../src/core/runner-host/remote/settings.js";
import {
  REMOTE_POOL_TOPIC,
  REMOTE_SUMMARY_TOPIC,
} from "../../../src/core/runner-host/remote/summary.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import type { RunnerAdapter, RunOptions } from "../../../src/core/types/runner.js";
import { POLICY, REPORT } from "../fake-channel.js";
import { fakeSshAt, type MockApi, mockAgent37Api } from "./providers/agent37-api-mock.js";
import { fake, refOf, servedHosts, VERSION } from "./share-fixture.js";

/*
 * Row 026-52 (spec 026 D20, D21): a repository whose `remote.json` entry
 * is a stack of named pools, and the daemons of its worktrees. Every
 * daemon shares one registry (`XDG_STATE_HOME`). Remote hosts are served
 * in this process: an `ssh` pool's target names how its connect ends
 * (`lan-down` unreachable, `lan-refused` a refusal, any other ready, after
 * `connectMs`). Each run records where it ran: `here`, or `remote <runner>`.
 */

/** `ssh` targets whose connect fails as unreachable, or refuses. */
export const DOWN = "lan-down";
export const REFUSED = "lan-refused";

export interface StackRepo {
  readonly env: NodeJS.ProcessEnv;
  readonly main: string;
  /** The mock Agent37 API; `down`, one that answers 503 to every call. */
  readonly api: MockApi;
  readonly down: { readonly url: string; readonly calls: string[] };
  /** Writes `remote.json` with `pools` and this repository's `entry`. */
  settings(pools: Record<string, unknown>, entry: Record<string, unknown>): void;
  /** A second worktree of the repository (`git worktree add`). */
  worktree(name: string): string;
  /** The registry's slot records, and its machines. */
  slots(): MachineRecord[];
  machines(): MachineRecord[];
  /** An agent37 pool on the mock API, or on the one answering 503. */
  agent37(extra?: Record<string, unknown>, down?: boolean): Record<string, unknown>;
}

/**
 * A repository under `scratch`, which the test file removes. `nodeVersion`
 * is what the fake Agent37 instance's Node answers: this process's, so its
 * bootstrap installs none (`test/version-sensitive.txt`).
 */
export async function stackRepo(scratch: string, nodeVersion: string): Promise<StackRepo> {
  const dir = realpathSync(mkdtempSync(join(scratch, "r-")));
  const main = join(dir, "repo");
  mkdirSync(join(main, "src"), { recursive: true });
  writeFileSync(join(main, "src/a.ts"), "export const a = 1;\n");
  execFileSync("git", ["init", "-q", main]);
  execFileSync("git", ["-C", main, "add", "."]);
  execFileSync("git", [
    "-C",
    main,
    "-c",
    "user.name=t",
    "-c",
    "user.email=t@t",
    "commit",
    "-qm",
    "a",
  ]);
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const down = await unavailableApi();
  onTestFinished(() => new Promise<void>((resolve) => down.server.close(() => resolve())));
  const ssh = fakeSshAt(dir);
  const node = join(ssh.bin, "remote-node");
  writeFileSync(node, `#!/bin/sh\necho ${nodeVersion}\n`, { mode: 0o755 });
  const env = {
    XDG_CONFIG_HOME: join(dir, "xdg"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: `${ssh.bin}:${process.env.PATH}`,
    AGENT37_API_KEY: "sk_test_pool_router_9c1d",
  };
  return {
    env,
    main,
    api,
    down,
    settings(pools, entry) {
      writeFileSync(
        remoteSettingsPath(env),
        JSON.stringify({ pools, repositories: { [main]: entry } }),
      );
    },
    worktree(name) {
      const at = join(dir, name);
      execFileSync("git", ["-C", main, "worktree", "add", "-q", at]);
      return realpathSync(at);
    },
    slots: () => readMachines(env).machines.filter((m) => m.provider === "slot"),
    machines: () => readMachines(env).machines.filter((m) => m.provider !== "slot"),
    agent37: (extra = {}, unavailable = false) => ({
      provider: "agent37",
      providerConfig: {
        apiBaseUrl: unavailable ? down.url : api.url,
        node,
        cache: ".squeal-remote",
        bootstrap: "tree-sync",
      },
      runners: ["vitest", "node-test"],
      lanes: ["edit", "background"],
      ...extra,
    }),
  };
}

/** An `ssh` pool at `target`. */
export function lan(target: string, extra: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    target,
    runners: ["vitest", "node-test"],
    lanes: ["edit", "background"],
    ...extra,
  };
}

/** An HTTP API that answers every call `503 no_capacity`. */
async function unavailableApi(): Promise<{ url: string; calls: string[]; server: Server }> {
  const calls: string[] = [];
  const server = createServer((request, response) => {
    calls.push(`${request.method} ${request.url}`);
    request.resume();
    response
      .writeHead(503, { "Content-Type": "application/json" })
      .end(JSON.stringify({ error: { code: "no_capacity", message: "No capacity." } }));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, calls, server };
}

export interface Daemon {
  readonly remote: DaemonRemote;
  readonly summaries: string[];
  /** The pool notes (`REMOTE_POOL_TOPIC`), oldest first. */
  readonly pools: string[];
  readonly notes: [string, string][];
  /** Each remote host started: `<target destination> <runner>`. */
  readonly started: string[];
  /** Where each run ran: `here <runner>` or `remote <runner>`. */
  readonly ran: string[];
  /** A runner wrapped on the remote, as the daemon's sets wrap theirs. */
  wrap(runner?: RemoteRunner): RunnerAdapter;
}

export interface DaemonSetup {
  readonly policy?: Policy;
  /** How long a ready connect takes. */
  readonly connectMs?: number;
  readonly heartbeatMs?: number;
  readonly now?: () => number;
  /** While it holds, every host's connect fails as unreachable. */
  readonly unreachable?: () => boolean;
  /** Row 026-54: told when a stack that waited for a lease got one. */
  readonly onBound?: () => void;
  /** Row 026-54: how often a waiting stack reads the registry. */
  readonly leaseRetryMs?: number;
}

/** A daemon's remote for the worktree at `root` of `repo`. */
export function daemonAt(repo: StackRepo, root: string, setup: DaemonSetup = {}): Daemon | null {
  const summaries: string[] = [];
  const pools: string[] = [];
  const notes: [string, string][] = [];
  const started: string[] = [];
  const ran: string[] = [];
  const remoteRoot = join(root, "..", `${root.split("/").at(-1)}-remote`);
  mkdirSync(remoteRoot, { recursive: true });
  const serve = servedHosts(
    root,
    remoteRoot,
    (options) => async (files) => {
      ran.push(`remote ${options.runner}`);
      return { ...REPORT, completedFiles: [...files] };
    },
    [],
  );
  const remote = createDaemonRemote({
    root,
    commonDir: join(repo.main, ".git"),
    version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(root, "squeal.mjs") },
    policy: () => setup.policy ?? DEFAULT_POLICY,
    note: (text, topic) => {
      if (topic === REMOTE_SUMMARY_TOPIC) summaries.push(text);
      else if (topic === REMOTE_POOL_TOPIC) pools.push(text);
      else notes.push([topic, text]);
    },
    lastNote: (topic) =>
      topic === REMOTE_SUMMARY_TOPIC
        ? summaries.at(-1)
        : topic === REMOTE_POOL_TOPIC
          ? pools.at(-1)
          : notes.findLast(([t]) => t === topic)?.[1],
    log: () => {},
    env: repo.env,
    daemonLive: () => "alive",
    ...(setup.heartbeatMs === undefined ? {} : { heartbeatMs: setup.heartbeatMs }),
    ...(setup.now === undefined ? {} : { now: setup.now }),
    ...(setup.onBound === undefined ? {} : { onBound: setup.onBound }),
    ...(setup.leaseRetryMs === undefined ? {} : { leaseRetryMs: setup.leaseRetryMs }),
    startHost: async (options) => {
      const target = options.target.destination;
      started.push(`${target} ${options.runner}`);
      if (target === DOWN || setup.unreachable?.() === true)
        throw new Error(`ssh: connect to host ${DOWN} port 22: No route to host`);
      if (target === REFUSED) throw new RemoteRefusal("remote.setup failed: exit 1");
      if (setup.connectMs !== undefined) await new Promise((r) => setTimeout(r, setup.connectMs));
      return serve(options);
    },
  });
  if (remote === null) return null;
  const made: RunnerAdapter[] = [];
  onTestFinished(async () => {
    remote.beginExit();
    for (const runner of made) await runner.close();
    await remote.release();
  });
  return {
    remote,
    summaries,
    pools,
    notes,
    started,
    ran,
    wrap(runner = "vitest") {
      const local = fake(runner, async (files) => {
        ran.push(`here ${runner}`);
        return { ...REPORT, completedFiles: [...files] };
      });
      const wrapped = remote.wrap({
        runner,
        local,
        start: { options: { childEnv: {} }, policy: () => POLICY },
      });
      made.push(wrapped);
      return wrapped;
    },
  };
}

let runs = 0;

/** A background run's options: every pool here sends background runs. */
export function background(): RunOptions {
  return {
    runId: `r${++runs}`,
    logDir: join(tmpdir(), "squeal-pool-router-logs"),
    timeoutMs: 60_000,
    lane: "vitest",
    background: true,
  };
}

/** The one test file of `runner`, as the fakes list it. */
export const fileOf = (runner: RemoteRunner) => refOf(runner);

/** Resolves once `done` holds, polling; rejects after `ms`. */
export async function until(done: () => boolean, ms = 10_000): Promise<void> {
  const end = Date.now() + ms;
  while (!done()) {
    if (Date.now() > end) throw new Error("timed out");
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}
