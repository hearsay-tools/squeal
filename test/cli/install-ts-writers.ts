import { type ChildProcess, execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { expect, onTestFinished, vi } from "vitest";
import { endpointAt, requestDaemon } from "../../src/core/daemon/client.js";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { lockFileFor } from "../../src/core/store/paths.js";
import {
  storeProcessLockPath,
  storeProcessSocketPath,
} from "../../src/core/store-process/paths.js";
import { isAlive } from "../daemon/strays.js";
import { testPause } from "../e2e/restart-evidence.js";

const cli = resolve("plugins/claude-code/dist/cli/squeal.mjs");
const startupMs = 5000;
/** The committed CLI answers with the checkout's version, which on main is stable's. */
const checkoutVersion = JSON.parse(readFileSync("package.json", "utf8")).version;

interface Fixture {
  env: NodeJS.ProcessEnv & { SQUEAL_NATIVE_HOME: string; SQUEAL_BIN_DIR: string };
  root: string;
  cwd: string;
  tools: string;
  home: string;
  install(): Promise<{ stderr: string }>;
}

// Check the open descriptor in the answering process, not the existence of
// its lock file. The relay can create store-code.sqlite before the store does.
function holds(pid: number, lock: string) {
  if (process.platform !== "linux") {
    const files = execFileSync("/usr/sbin/lsof", ["-nP", "-p", String(pid), "-Fn"], {
      encoding: "utf8",
      timeout: 1000,
    });
    return files.split("\n").includes(`n${lock}`);
  }
  const dir = `/proc/${pid}/fd`;
  return readdirSync(dir).some((fd) => {
    try {
      return readlinkSync(join(dir, fd)) === lock;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
      throw error;
    }
  });
}

async function readyWriters(f: Fixture, daemonPid: number) {
  const { cwd } = f;
  const id = worktreeIdFor(cwd);
  const daemon = socketPathFor(id, f.env);
  const store = storeProcessSocketPath(f.root, "code", f.env);
  const end = performance.now() + startupMs;
  async function ready(socket: string, root: string, worktreeId: string, lock: string) {
    // bindAt publishes by rename only after listen. Once visible, fail on
    // replacement or connection failure instead of accepting a successor.
    expect(dirname(socket)).toBe(f.env.XDG_RUNTIME_DIR);
    while (!existsSync(socket) && performance.now() < end) await sleep(20);
    const endpoint = endpointAt(socket);
    if (!endpoint) throw Error(`No socket: ${socket}`);
    let identity: { pid: number; startedAt: number } | undefined;
    while (performance.now() < end) {
      const ping = await requestDaemon(socket, { type: "ping" }, end - performance.now(), endpoint);
      if (!ping.ok || ping.type !== "ping") throw Error(`No ping from ${socket}`);
      expect(Number.isSafeInteger(ping.pid) && ping.pid > 0).toBe(true);
      expect(Number.isSafeInteger(ping.startedAt)).toBe(true);
      identity ??= { pid: ping.pid, startedAt: ping.startedAt };
      expect(ping).toMatchObject({
        schemaVersion: 1,
        root,
        worktreeId,
        squealVersion: checkoutVersion,
        ...identity,
      });
      if (ping.phase === "ready") {
        expect(endpointAt(socket)).toEqual(endpoint);
        expect(holds(ping.pid, lock), `PID ${ping.pid}: ${lock}`).toBe(true);
        return { ...identity, endpoint };
      }
      await sleep(20);
    }
    throw Error(`Not ready: ${socket}`);
  }
  const work = await ready(daemon, cwd, id, lockFileFor(f.root, id));
  expect(work.pid).toBe(daemonPid);
  const code = await ready(store, f.root, "", storeProcessLockPath(f.root, "code"));
  expect(code.pid).not.toBe(work.pid);
  expect(endpointAt(daemon)).toEqual(work.endpoint);
  expect(performance.now()).toBeLessThan(end);
  expect(isAlive(work.pid) && isAlive(code.pid)).toBe(true);
  return { work, code };
}

// The installer queries pid=,ppid=,args= between these scans too. Gate only
// the second inventory. Neither scan's rows are read or changed by the gate.
function gateSecondScan(f: Fixture) {
  writeFileSync(
    join(f.tools, "ps"),
    `#!/bin/sh
set -eu
if [ "$*" = "-ww -U $(id -u) -o pid=,args=" ]; then
  if [ -f "$HOME/first" ]; then
    touch "$HOME/second"
    node -e '
      const exists = require("node:fs").existsSync;
      const end = performance.now() + ${startupMs};
      while (!exists(process.env.HOME + "/ready")) {
        if (exists(process.env.HOME + "/abort") || performance.now() >= end) process.exit(1);
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
      }'
  else
    touch "$HOME/first"
  fi
fi
exec /bin/ps "$@"
`,
    { mode: 0o755 },
  );
}

async function cleanup(child: ChildProcess, stores: string) {
  try {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      const exit = once(child, "exit");
      child.kill("SIGTERM");
      child.kill("SIGCONT");
      const force = setTimeout(() => child.kill("SIGKILL"), 2000);
      try {
        await exit;
      } finally {
        clearTimeout(force);
      }
    }
  } finally {
    // SIGTERM normally lets the daemon release its own children. Close
    // admission even if it died first. Never signal a recorded PID.
    const closed = `${stores}.closed`;
    renameSync(stores, closed);
    const pids = readdirSync(closed).map(Number);
    await vi.waitFor(() => expect(pids.filter((pid) => isAlive(pid))).toEqual([]), {
      timeout: startupMs,
    });
  }
}

async function daemon(f: Fixture, pause = false) {
  const stores = join(f.home, "stores");
  mkdirSync(stores);
  const env = pause ? { ...f.env, ...testPause("store-open") } : f.env;
  const preload = pathToFileURL(join(import.meta.dirname, "install-store-owner.mjs"));
  const child = spawn("node", [cli, "daemon", "."], {
    cwd: f.cwd,
    env: { ...env, NODE_OPTIONS: `${env.NODE_OPTIONS ?? ""} --import=${preload}` },
  });
  // Registered after the home removal so this runs first, even on timeout.
  onTestFinished(() => cleanup(child, stores));
  await once(child, "spawn");
  if (!child.pid) throw Error("No TS daemon");
  return { child, pid: child.pid };
}

// Fail after the store starts but before its first ping, without a daemon
// left to release it. Only the test-finished hook can clean it up now.
export async function loseDaemon(f: Fixture) {
  const { child } = await daemon(f);
  const socket = storeProcessSocketPath(f.root, "code", f.env);
  await vi.waitFor(() => expect(existsSync(socket)).toBe(true), { timeout: startupMs });
  const exit = once(child, "exit");
  expect(child.kill("SIGKILL")).toBe(true);
  expect(await exit).toEqual([null, "SIGKILL"]);
  const pids = readdirSync(join(f.home, "stores")).map(Number);
  expect(pids.some((pid) => isAlive(pid))).toBe(true);
}

export async function drainWriters(f: Fixture, version: string) {
  const { pid } = await daemon(f);
  const { code } = await readyWriters(f, pid);
  const { stderr } = await f.install();
  const lines = stderr.split("\n");
  expect(lines).toContain(`TS daemon PID ${pid}: ${f.cwd}`);
  expect(lines).toContain(`TS store-process PID ${code.pid}: ${dirname(f.root)}`);
  expect(readlinkSync(join(f.env.SQUEAL_NATIVE_HOME, "current"))).toBe(`versions/${version}`);
  await vi.waitFor(() => {
    expect(() => process.kill(pid, 0)).toThrow(/ESRCH/);
    expect(isAlive(code.pid)).toBe(false);
  });
}

export async function lateStore(f: Fixture) {
  const { cwd } = f;
  gateSecondScan(f);
  const { child, pid } = await daemon(f, true);
  await vi.waitFor(
    () => {
      const state = execFileSync("/bin/ps", ["-p", String(pid), "-o", "state="], {
        encoding: "utf8",
        timeout: 1000,
      });
      expect(state.trim()).toMatch(/^T/);
    },
    { timeout: startupMs },
  );
  expect(holds(pid, lockFileFor(f.root, worktreeIdFor(cwd)))).toBe(true);
  const result = f.install().then(
    ({ stderr }) => ({ code: 0, stderr }),
    (error: { code: number; stderr: string }) => ({ code: error.code, stderr: error.stderr }),
  );
  try {
    await vi.waitFor(() => expect(existsSync(join(f.home, "second"))).toBe(true), {
      timeout: startupMs,
    });
    expect(existsSync(storeProcessSocketPath(f.root, "code", f.env))).toBe(false);
    child.kill("SIGCONT");
    const writers = await readyWriters(f, pid);
    writeFileSync(join(f.home, "ready"), "");
    const { code, stderr } = await result;
    expect(code, stderr).toBe(1);
    expect(stderr.split("\n").filter((line) => line.startsWith("TS "))).toEqual([
      `TS daemon PID ${pid}: ${cwd}`,
    ]);
    expect(stderr).toContain("squeal install: daemon list changed; retry");
    for (const path of [
      join(f.env.SQUEAL_NATIVE_HOME, "current"),
      join(f.env.SQUEAL_BIN_DIR, "squeal"),
    ]) {
      expect(lstatSync(path, { throwIfNoEntry: false })).toBeUndefined();
    }
    // Both original incarnations must still serve and hold their locks before teardown.
    expect(await readyWriters(f, pid)).toEqual(writers);
  } finally {
    writeFileSync(join(f.home, "abort"), "");
    await result;
  }
}
