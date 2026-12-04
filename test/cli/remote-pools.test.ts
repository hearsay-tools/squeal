import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import type { CliIo } from "../../src/cli/main.js";
import { poolsCommand } from "../../src/cli/remote.js";
import {
  machinesPath,
  readMachines,
  recordMachine,
} from "../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../src/core/runner-host/remote/presence.js";
import type { MachineRecord } from "../../src/core/runner-host/remote/provider.js";
import { remoteSettingsPath } from "../../src/core/runner-host/remote/settings.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";

/*
 * Row 026-53 (spec 026 D23.2, D23.3): `squeal pools list`, `prune` and
 * `sleep` with pools and slot records, over a temp `XDG_STATE_HOME` and
 * `XDG_CONFIG_HOME`. Records with no pool keep their line of before;
 * each pool lists `leased n / maxLeases`, its slots and its machines; an
 * orphaned pool is named. A slot record is never a machine.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-remote-pools-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const MINUTE = 60_000;
let n = 0;

function user() {
  const dir = join(scratch, `u${++n}`);
  const calls = join(dir, "calls.log");
  mkdirSync(join(dir, "config", "squeal"), { recursive: true });
  const hook = join(dir, "hook.mjs");
  writeFileSync(
    hook,
    `import { appendFileSync } from "node:fs";\nappendFileSync(${JSON.stringify(calls)}, process.argv[2] + " " + process.env.SQUEAL_MACHINE_ID + "\\n");`,
  );
  const env: NodeJS.ProcessEnv = {
    XDG_CONFIG_HOME: join(dir, "config"),
    XDG_STATE_HOME: join(dir, "state"),
    HOME: join(dir, "home"),
    PATH: process.env.PATH,
  };
  const cmd = (name: string) => ({
    acquire: ["unused"],
    sleep: [process.execPath, hook, `sleep-${name}`],
    release: [process.execPath, hook, `release-${name}`],
  });
  writeFileSync(
    remoteSettingsPath(env),
    JSON.stringify({
      pools: {
        local: { provider: "local", maxLeases: 2 },
        cloud: { provider: "command", providerConfig: cmd("cloud"), keep: 1 },
      },
      repositories: {
        "/repo": { stack: ["local", "cloud"] },
        "/old": { provider: "command", providerConfig: cmd("old") },
      },
    }),
  );
  const worktree = join(dir, "worktree");
  mkdirSync(worktree, { recursive: true });
  return {
    env,
    worktree,
    calls: () => {
      try {
        return readFileSync(calls, "utf8").trim().split("\n");
      } catch {
        return [];
      }
    },
  };
}

function track(env: NodeJS.ProcessEnv, over: Partial<MachineRecord>): void {
  recordMachine(
    {
      provider: "command",
      id: "cmd:x",
      worktreeId: "w" as WorktreeId,
      worktreeRoot: "/w" as AbsolutePath,
      repositoryKey: "/repo",
      destination: "dev@host",
      sshArgs: [],
      places: { node: "node", cache: "c" },
      capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
      status: "awake",
      template: "t",
      createdAt: Date.UTC(2026, 10, 24, 8),
      lastUsedAt: Date.UTC(2026, 10, 24, 9),
      ...over,
    } as MachineRecord,
    env,
  );
}

/** A slot of `pool` held by the worktree at `root`, heartbeat `minutesAgo`; in another scope, so no daemon is read. */
function slot(
  env: NodeJS.ProcessEnv,
  pool: string,
  index: number,
  root: string,
  minutesAgo: number,
) {
  const lease = {
    worktreeId: `h${index}` as WorktreeId,
    worktreeRoot: root as AbsolutePath,
    scope: "far mnt:[1]",
    leaseSeenAt: Date.now() - minutesAgo * MINUTE - 30_000,
  };
  track(env, {
    provider: "slot",
    id: `slot:${pool}:${index}`,
    pool,
    slotIndex: index,
    worktreeId: lease.worktreeId,
    worktreeRoot: lease.worktreeRoot,
    scope: lease.scope,
    lease,
    destination: "",
    template: "",
    capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
  });
}

async function remote(args: string[], env: NodeJS.ProcessEnv, cwd = scratch) {
  let stdout = "";
  let stderr = "";
  const io: CliIo = {
    stdout: (t) => {
      stdout += t;
    },
    stderr: (t) => {
      stderr += t;
    },
    cwd,
    env,
  };
  const code = await poolsCommand(args, io, { ask: async () => null });
  return { code, stdout, stderr };
}

/** The fixture of the list tests: two slots of `local`, a cloud machine, an orphan pool's machine, a legacy machine. */
function listed() {
  const u = user();
  slot(u.env, "local", 0, "/w/a", 0);
  slot(u.env, "local", 1, "/w/b", 20);
  track(u.env, {
    id: "cmd:c1",
    worktreeId: "c" as WorktreeId,
    worktreeRoot: u.worktree as AbsolutePath,
    pool: "cloud",
    status: "detached",
    lease: null,
    detachedAt: Date.now() - 60 * MINUTE - 30_000,
  });
  track(u.env, {
    id: "cmd:lost",
    worktreeId: "l" as WorktreeId,
    worktreeRoot: u.worktree as AbsolutePath,
    pool: "vanished",
    capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
  });
  track(u.env, {
    id: "cmd:legacy",
    worktreeId: "o" as WorktreeId,
    worktreeRoot: u.worktree as AbsolutePath,
    repositoryKey: "/old",
    capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
  });
  return u;
}

describe("squeal pools list by pool (row 026-53, D23.2)", () => {
  it("groups by pool with leased n / maxLeases, each slot, its machines, and the orphaned pool", async () => {
    const u = listed();
    const out = await remote(["list"], u.env);
    expect(out.code).toBe(0);
    const at = "last used 2026-11-24T09:00:00.000Z";
    expect(out.stdout.split("\n")).toEqual([
      `Pools and machines (${machinesPath(u.env)}):`,
      `  cmd:legacy  command  awake  ${u.worktree}  ${at}`,
      "pool local (local): leased 1 / 2",
      expect.stringMatching(/^ {2}slot 0 {2}\/w\/a \(far mnt:\[1\]\), heartbeat 3\d s ago$/),
      "  slot 1  /w/b (far mnt:[1]), heartbeat 20 min ago  expired, `squeal pools prune` removes it",
      "pool cloud (command): leased 0 / no maxLeases",
      expect.stringMatching(
        /^ {2}cmd:c1 {2}command {2}detached .* {2}template t {2}unleased, kept 1 of keep 1, 6 h 59 min left of keepHours 8$/,
      ),
      "pool vanished: orphaned, pools.json has no such pool",
      `  cmd:lost  command  awake  ${u.worktree}  ${at}`,
      "",
    ]);
  });

  it("keeps --json additive: machines without slots, each with its pool; slots; pools by name", async () => {
    const u = listed();
    const json = JSON.parse((await remote(["list", "--json"], u.env)).stdout);
    expect(json.path).toBe(machinesPath(u.env));
    expect(json.machines.map((m: MachineRecord) => [m.id, m.pool])).toEqual([
      ["cmd:c1", "cloud"],
      ["cmd:lost", "vanished"],
      ["cmd:legacy", undefined],
    ]);
    expect(json.machines[1]).toMatchObject({ orphaned: true });
    expect(json.machines[0]).toMatchObject({ keep: 1, keepHours: 8, kept: 1 });
    expect(json.slots).toMatchObject([
      { id: "slot:local:0", pool: "local", slotIndex: 0, leaseHeld: true },
      { id: "slot:local:1", pool: "local", slotIndex: 1, leaseHeld: false },
    ]);
    expect(json.slots[0].heartbeatAgeMs).toBeGreaterThanOrEqual(30_000);
    expect(json.slots[0].heartbeatAgeMs).toBeLessThan(MINUTE);
    expect(json.pools).toEqual({
      local: { provider: "local", maxLeases: 2, leased: 1, keep: null, kept: 0, orphaned: false },
      cloud: { provider: "command", maxLeases: null, leased: 0, keep: 1, kept: 1, orphaned: false },
      vanished: { provider: null, maxLeases: null, leased: 0, keep: null, kept: 0, orphaned: true },
    });
  });

  it("lists the configured pools when no record is tracked", async () => {
    const u = user();
    expect((await remote(["list"], u.env)).stdout).toBe(
      [
        `Pools and machines (${machinesPath(u.env)}):`,
        "pool local (local): leased 0 / 2",
        "pool cloud (command): leased 0 / no maxLeases",
        "",
      ].join("\n"),
    );
  });
});

describe("squeal pools prune and sleep with slots (row 026-53, D23.3)", () => {
  it("removes an expired slot, keeps a held one, keeps and names the orphan, runs no hook for a slot", async () => {
    const u = listed();
    const dry = await remote(["prune", "--dry-run"], u.env);
    expect(dry.stdout).toContain(
      "would remove lease slot 1 of pool local of worktree /w/b, whose lease expired (recorded in far mnt:[1])\n",
    );
    expect(readMachines(u.env).machines.map((m) => m.id)).toContain("slot:local:1");
    const out = await remote(["prune"], u.env);
    expect(out.code).toBe(0);
    expect(out.stdout).toContain(
      "removed lease slot 1 of pool local of worktree /w/b, whose lease expired (recorded in far mnt:[1])\n",
    );
    expect(out.stdout).toContain(`kept cmd:lost (command) of worktree ${u.worktree}: orphaned: `);
    // W1 (row 026-102) renames prune.ts's text to pools.json; tightened at integration.
    expect(out.stdout).toMatch(
      /orphaned: (?:pools|remote)\.json has no pool "vanished" of its provider\n/,
    );
    expect(readMachines(u.env).machines.map((m) => m.id)).toEqual([
      "slot:local:0",
      "cmd:c1",
      "cmd:lost",
      "cmd:legacy",
    ]);
    expect(u.calls()).toEqual([]);
  });

  it("sleeps the worktree's machine and never takes its slot for one", async () => {
    const u = user();
    slot(u.env, "local", 0, u.worktree, 0);
    expect(await remote(["sleep", u.worktree], u.env)).toMatchObject({
      code: 1,
      stderr: `squeal pools sleep: no remote machine is tracked for ${u.worktree}\n`,
    });
    track(u.env, {
      id: "cmd:c1",
      worktreeRoot: u.worktree as AbsolutePath,
      pool: "cloud",
      scope: machineScope(),
    });
    const out = await remote(["sleep", u.worktree], u.env);
    expect(out).toEqual({ code: 0, stdout: "cmd:c1: asked to sleep\n", stderr: "" });
    expect(u.calls()).toEqual(["sleep-cloud c1"]);
  });
});
