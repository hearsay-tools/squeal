import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { remoteCommand } from "../../../src/cli/remote.js";
import {
  readMachines,
  recordMachine,
} from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import { type MachineRecord, recordOf } from "../../../src/core/runner-host/remote/provider.js";
import { createAgent37Provider } from "../../../src/core/runner-host/remote/providers/agent37/index.js";
import { pruneRemovedWorktrees } from "../../../src/core/runner-host/remote/prune.js";
import { remoteSettingsPath } from "../../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { fakeSshAt, mockAgent37Api } from "./providers/agent37-api-mock.js";

/*
 * Row 026-53 (spec 026 D19.8, D23.3): an unleased Agent37 machine of a
 * named pool, its repository entry a stack, is evicted by that pool's
 * `keepHours` and deleted through that pool's `providerConfig` (its API
 * base URL), by the start prune and by `squeal remote prune`. The
 * repository has no legacy entry, so a prune that read one would find
 * none. A local Agent37 API and a fake `ssh`; nothing reaches the network
 * or the real home.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-prune-pools-a37-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const NODE_VERSION = "v99.1.2";
const provider = createAgent37Provider({
  pollMs: 5,
  readyMs: 5_000,
  cli: ["/opt/node", "/opt/squeal dist/cli/squeal.mjs"],
});
let n = 0;

/** A repository stacked on pool `cloud` (keepHours 1), with one machine of it detached two hours ago. */
async function setup() {
  const dir = join(scratch, `s${++n}`);
  const root = join(dir, "worktree") as AbsolutePath;
  mkdirSync(root, { recursive: true });
  execFileSync("git", ["-C", root, "init", "-q"]);
  const api = await mockAgent37Api();
  onTestFinished(() => api.close());
  const ssh = fakeSshAt(dir);
  const env: NodeJS.ProcessEnv = {
    PATH: `${ssh.bin}:${process.env.PATH}`,
    HOME: join(dir, "no-home"),
    XDG_CONFIG_HOME: join(dir, "config"),
    XDG_STATE_HOME: join(dir, "state"),
    AGENT37_API_KEY: "sk_test_prune_pools_5d1e",
  };
  const node = join(ssh.bin, "remote-node");
  writeFileSync(node, `#!/bin/sh\necho ${NODE_VERSION}\n`, { mode: 0o755 });
  const config = { node, cache: ".squeal-remote", apiBaseUrl: api.url };
  mkdirSync(join(dir, "config", "squeal"), { recursive: true });
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      pools: { cloud: { provider: "agent37", providerConfig: config, keepHours: 1, maxLeases: 2 } },
      repositories: { [root]: { stack: ["cloud"] } },
    }),
  );
  const request = {
    repositoryKey: root,
    worktreeId: `wt-${n}` as WorktreeId,
    worktreeRoot: root,
    commonDir: join(root, ".git") as AbsolutePath,
    remoteUrls: [],
    nodeVersion: NODE_VERSION,
    log: () => {},
    env,
    pool: "cloud",
  };
  const machine = await provider.acquire(request, config);
  recordMachine(recordOf(machine, request, Date.now()), env);
  const record = readMachines(env).machines[0] as MachineRecord;
  const instance = (record.state as { instanceId: string }).instanceId;
  api.instances.set(instance, "sleeping");
  recordMachine(
    { ...record, status: "detached", lease: null, detachedAt: Date.now() - 2 * 3_600_000 },
    env,
  );
  api.calls.length = 0;
  return { api, env, instance, record };
}

describe("an Agent37 machine of a named pool (row 026-53)", () => {
  it("is evicted by its pool's keepHours and deleted with its pool's config at the start prune", async () => {
    const s = await setup();
    expect(s.record.pool).toBe("cloud");
    const result = await pruneRemovedWorktrees({
      env: s.env,
      providerOf: (kind) => (kind === "agent37" ? provider : null),
      scope: machineScope(),
      daemonLive: () => "absent",
    });
    expect(result.outcomes).toMatchObject([
      { kind: "released", cause: { kind: "evicted", why: "age", keepHours: 1 } },
    ]);
    expect(s.api.calls.map((c) => `${c.method} ${c.path}`)).toEqual([
      `DELETE /v1/instances/${s.instance}`,
    ]);
    expect(readMachines(s.env).machines).toEqual([]);
  });

  it("is deleted the same way by squeal remote prune", async () => {
    const s = await setup();
    const out: string[] = [];
    const code = await remoteCommand(["prune"], {
      stdout: (t) => out.push(t),
      stderr: (t) => out.push(t),
      env: s.env,
    });
    expect({ code, out: out.join("") }).toMatchObject({
      code: 0,
      out: expect.stringContaining(`released ${s.record.id} (agent37)`),
    });
    expect(s.api.calls.map((c) => `${c.method} ${c.path}`)).toEqual([
      `DELETE /v1/instances/${s.instance}`,
    ]);
    expect(readMachines(s.env).machines).toEqual([]);
  });
});
