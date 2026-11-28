import { spawn } from "node:child_process";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { onTestFinished } from "vitest";
import { socketPathFor } from "../../src/core/daemon/paths.js";
import { worktreeIdFor } from "../../src/core/fs/git-layout.js";
import { readMachines } from "../../src/core/runner-host/remote/machines-store.js";
import type { MachineRecord } from "../../src/core/runner-host/remote/provider.js";
import { remoteSettingsPath } from "../../src/core/runner-host/remote/settings.js";
import type { DaemonSuite, FixtureRepo } from "../daemon/helpers.js";
import { recorded } from "../harness/helpers.js";
import { git } from "../hash/git-repo.js";
import { type MockApi, mockAgent37Api } from "../runner-host/remote/providers/agent37-api-mock.js";
import { remoteFixture } from "./spec-026-remote-fixture.js";

/*
 * Spec 026 row 026-48 (Slice 1, D14 to D17): what the Slice 1 end-to-end
 * tests share. An `agent37` lane over the row 026-15 mock API (plain HTTP
 * on 127.0.0.1) and a fake `ssh` that gives each instance its own
 * "machine": a directory named for the destination's host
 * (`<id>.agent37.app`), with its own HOME and XDG_RUNTIME_DIR. The lane is
 * keyed by the repository's `origin` URL, so every worktree of the fixture
 * finds it and shares one repository key. Nothing reaches the network, the
 * real HOME or a credential.
 */

/** The fixture's `origin`: the lane's key and the machines' repository key. */
export const ORIGIN = "https://git.example.test/squeal/slice1-fixture.git";

/** The lifecycle disk check of `spec-026-remote.test.ts`: a limit a slow sandbox disk stays under. */
const DISK = { maxWriteMs: 5_000, onSlowDisk: "warn" } as const;

/** The remote cache each machine's tree is under. */
export const CACHE = ".squeal-remote";

export interface Slice1World {
  readonly repo: FixtureRepo;
  readonly api: MockApi;
  /** Each machine's HOME, by its host (`<id>.agent37.app`). */
  readonly hosts: string;
  /** The `ssh` argument lists run so far, oldest first. */
  ssh(): string[][];
  /** Writes `remote.json` with the agent37 lane plus `entry`, under the `origin` key. */
  lane(entry?: Record<string, unknown>): void;
  /** Writes `remote.json` with exactly `entry` under the `origin` key. */
  rawLane(entry: Record<string, unknown>): void;
  /** A new worktree of the fixture's repository, named `name`, on a branch of its own. */
  worktree(name: string): FixtureRepo;
  /** The registry's records, as the daemons wrote them. */
  machines(): readonly MachineRecord[];
  /** The API calls of `method` whose path matches `path`. */
  count(method: string, path: RegExp): number;
}

/**
 * A remote fixture (`remoteFixture`) whose lane is `agent37` over a mock API
 * and per-instance machines; `entry` is added to the lane.
 */
export async function slice1World(
  suite: DaemonSuite,
  entry: Record<string, unknown> = {},
  files: Record<string, string> = {},
): Promise<Slice1World> {
  const world = remoteFixture(suite, {}, files);
  const { repo } = world;
  git(repo.root, ["remote", "add", "origin", ORIGIN]);
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const fake = fakeSshByHost(join(world.home, ".."));
  for (const name of [
    "NO_PROXY",
    "no_proxy",
    "https_proxy",
    "http_proxy",
    "HTTPS_PROXY",
    "HTTP_PROXY",
  ]) {
    delete repo.env[name];
  }
  Object.assign(repo.env, {
    PATH: `${fake.bin}:${repo.env.PATH ?? ""}`,
    AGENT37_API_KEY: "sk_e2e_slice1_0c4d",
  });
  const write = (lane: Record<string, unknown>) => {
    const path = remoteSettingsPath(repo.env);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, JSON.stringify({ repositories: { [ORIGIN]: lane } }));
  };
  const lane = (more: Record<string, unknown> = {}) =>
    write({
      provider: "agent37",
      providerConfig: {
        apiBaseUrl: api.url,
        node: process.execPath,
        cache: CACHE,
        bootstrap: "tree-sync",
      },
      lanes: "all",
      runners: "all",
      whenLost: "not-run",
      diskCheck: DISK,
      ...more,
    });
  lane(entry);
  return {
    repo,
    api,
    hosts: fake.hosts,
    ssh: fake.argv,
    lane,
    rawLane: write,
    worktree: (name) => worktreeOf(repo, name),
    machines: () => readMachines(repo.env).machines,
    count: (method, path) =>
      api.calls.filter((c) => c.method === method && path.test(c.path)).length,
  };
}

/** `git worktree add` of `repo` beside it: a FixtureRepo sharing its store, runtime dir and env. */
function worktreeOf(repo: FixtureRepo, name: string): FixtureRepo {
  const path = join(dirname(repo.root), name);
  git(repo.root, ["worktree", "add", "-q", "-b", name, path]);
  const root = realpathSync(path);
  const worktreeId = worktreeIdFor(root);
  return {
    root,
    commonDir: repo.commonDir,
    worktreeId,
    runtimeDir: repo.runtimeDir,
    socketPath: socketPathFor(worktreeId, { XDG_RUNTIME_DIR: repo.runtimeDir }),
    env: repo.env,
    cleanup: () => {},
  };
}

/**
 * A fake `ssh` in `<dir>/bin` that logs its arguments to `<dir>/ssh.jsonl`,
 * skips its options, and runs the command with `sh -c` in
 * `<dir>/hosts/<host>`: the destination's host after `@`, its own HOME and
 * XDG_RUNTIME_DIR. So each Agent37 instance is a machine of its own.
 */
export function fakeSshByHost(dir: string): { bin: string; hosts: string; argv: () => string[][] } {
  const bin = join(dir, "bin-by-host");
  const hosts = join(dir, "hosts");
  const log = join(dir, "ssh-by-host.jsonl");
  mkdirSync(bin, { recursive: true });
  mkdirSync(hosts, { recursive: true });
  const ssh = join(bin, "ssh");
  writeFileSync(
    ssh,
    [
      "#!/bin/sh",
      `${JSON.stringify(process.execPath)} -e 'require("fs").appendFileSync(process.argv[1], JSON.stringify(process.argv.slice(2)) + "\\n")' ${JSON.stringify(log)} "$@"`,
      'while [ $# -gt 0 ]; do case "$1" in -T) shift ;; -o|-i) shift 2 ;; *) break ;; esac; done',
      'host="${1#*@}"',
      `home=${JSON.stringify(hosts)}/"$host"`,
      'mkdir -p "$home/.runtime"',
      'cd "$home" && HOME="$home" XDG_RUNTIME_DIR="$home/.runtime" exec sh -c "$2"',
      "",
    ].join("\n"),
  );
  chmodSync(ssh, 0o755);
  return {
    bin,
    hosts,
    argv: () => {
      if (!existsSync(log)) return [];
      return readLines(log).map((line) => JSON.parse(line) as string[]);
    },
  };
}

function readLines(path: string): string[] {
  return readFileSync(path, "utf8")
    .split("\n")
    .filter((line) => line !== "");
}

/** The tree directories under the remote cache of the machine at `home`. */
export function treesOn(home: string): string[] {
  const trees = join(home, CACHE, "squeal", "trees");
  return existsSync(trees) ? readdirSync(trees).sort() : [];
}

/** The host directory of an Agent37 instance id. */
export function hostOf(world: Slice1World, instanceId: string): string {
  return join(world.hosts, `${instanceId}.agent37.app`);
}

/** The instance id of a record (`agent37:<region>:<type>:<id>`). */
export function instanceOf(record: Pick<MachineRecord, "id">): string {
  return record.id.split(":").at(-1) ?? "";
}

/**
 * Claude Code's two Stop handlers at once (`stop.mjs`, `stop-slow.mjs`), as
 * the plugin runs them, for `repo`: their stdout and exit codes.
 */
export async function stopHooks(
  suite: DaemonSuite,
  repo: FixtureRepo,
): Promise<{ code: number | null; stdout: string }[]> {
  const dist = dirname(dirname(suite.cli));
  const input = recorded("stop", repo.root);
  const one = (entry: string) =>
    new Promise<{ code: number | null; stdout: string }>((resolve, reject) => {
      const child = spawn(
        process.execPath,
        ["--disable-warning=ExperimentalWarning", join(dist, entry)],
        { cwd: repo.root, env: repo.env, stdio: ["pipe", "pipe", "pipe"] },
      );
      let stdout = "";
      child.stdout.setEncoding("utf8").on("data", (chunk: string) => {
        stdout += chunk;
      });
      child.on("error", reject);
      child.on("close", (code) => resolve({ code, stdout }));
      child.stdin.end(input);
    });
  return Promise.all([one("stop.mjs"), one("stop-slow.mjs")]);
}

/** Polls `check` every 200 ms until it holds or `ms` pass; returns whether it held. */
export async function eventually(check: () => boolean, ms = 60_000): Promise<boolean> {
  const deadline = Date.now() + ms;
  while (Date.now() < deadline) {
    if (check()) return true;
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  return check();
}
