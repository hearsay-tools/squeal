import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, onTestFinished } from "vitest";
import {
  createDaemonRemote,
  type DaemonRemote,
} from "../../../src/core/runner-host/remote/daemon-lane.js";
import {
  type ExecTreeOptions,
  execTreeOver,
} from "../../../src/core/runner-host/remote/exec-host.js";
import { readMachines } from "../../../src/core/runner-host/remote/machines-store.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import { inProcessHost } from "../fake-channel.js";
import { commandHooks, disk } from "./command-machine-fixture.js";
import { VERSION } from "./share-fixture.js";

/*
 * Row 030-03 (spec 030 D3, D4): a worktree's remote over a `command`
 * machine whose hooks log their calls, with no lane wrapped, so nothing but
 * `squeal exec` reaches it. Each command's tree host is served in this
 * process over one remote tree (`execTreeOver`), as `openExecTree` would
 * start it over ssh.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-exec-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;

/** `entry`: the repository's `pools.json` entry beside its `command` provider; `stack`: a stack instead. */
export function execMachine(
  entry: Record<string, unknown> = {},
  options: {
    readonly policy?: Policy;
    /** The settings file of a stack, given the `command` pool and the repository's key; absent, a legacy entry. */
    readonly stack?: (provider: object, key: string) => object;
  } = {},
) {
  const dir = join(scratch, `m${++n}`);
  const root = join(dir, "repo");
  const remoteRoot = join(dir, "remote", "root");
  mkdirSync(join(root, "src"), { recursive: true });
  mkdirSync(remoteRoot, { recursive: true });
  mkdirSync(join(dir, "xdg", "squeal"), { recursive: true });
  writeFileSync(join(root, "src/a.ts"), "export const a = 1;\n");
  execFileSync("git", ["init", "-q", root]);
  const real = realpathSync(root);
  const hooks = commandHooks(dir, {});
  const env = {
    XDG_CONFIG_HOME: join(dir, "xdg"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: process.env.PATH,
  };
  const provider = { provider: "command", providerConfig: hooks.providerConfig, runners: "all" };
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify(
      options.stack === undefined
        ? { repositories: { [real]: { ...provider, ...entry } } }
        : options.stack({ ...provider, ...entry }, real),
    ),
  );
  const opened: ExecTreeOptions[] = [];
  const logs: string[] = [];
  const openExecTree = async (o: ExecTreeOptions) => {
    opened.push(o);
    const served = inProcessHost(
      async () => {
        throw new Error("an exec host starts no runner");
      },
      VERSION,
      { tree: createTreeHost(remoteRoot, () => {}) },
    );
    onTestFinished(() => served.channel.kill());
    return execTreeOver(served.channel, {
      target: o.target,
      root: o.root,
      treeRoot: remoteRoot,
      ...(o.log === undefined ? {} : { log: o.log }),
    });
  };
  const remote = createDaemonRemote({
    root: real,
    commonDir: join(real, ".git"),
    version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(dir, "squeal.mjs") },
    policy: () => options.policy ?? DEFAULT_POLICY,
    note: () => {},
    lastNote: () => undefined,
    log: (line) => logs.push(line),
    env,
    openExecTree,
    probeDisk: async () => disk(0.5),
    // Another worktree's slot in the registry stands while the test runs.
    daemonLive: () => "alive",
  }) as DaemonRemote;
  onTestFinished(async () => {
    remote?.beginExit();
    await remote?.release();
  });
  const ownerAt = join(dirname(remoteRoot), "owner.json");
  return {
    remote,
    env,
    root: real,
    remoteRoot,
    opened,
    logs,
    calls: hooks.calls,
    owner: (): { readonly dirty?: boolean } => JSON.parse(readFileSync(ownerAt, "utf8")),
    status: () => readMachines(env).machines[0]?.status,
  };
}
