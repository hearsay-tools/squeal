import { execFile } from "node:child_process";
import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { afterAll, describe, expect, it } from "vitest";
import {
  type Claimant,
  claimLease,
  evictions,
  groupOf,
  inGroup,
  LEASE_TTL_MS,
  type LeaseOwner,
  leaseExpired,
  releaseLease,
  renewLease,
} from "../../../src/core/runner-host/remote/lease.js";
import {
  readMachines,
  recordMachine,
} from "../../../src/core/runner-host/remote/machines-store.js";
import { machineScope } from "../../../src/core/runner-host/remote/presence.js";
import type { MachineRecord } from "../../../src/core/runner-host/remote/provider.js";
import type { Liveness } from "../../../src/core/runner-host/remote/prune-unused.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";

/*
 * Spec 026 D15.3, D15.4, D15.7 (row 026-45): worktrees of one repository
 * lease its shareable machines through `remote-machines.json`. Every case
 * names its own state directory; `daemonLive` stands for the store's
 * daemon record of each worktree. Nothing calls a provider.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-lease-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const MINUTE = 60_000;
const NOW = Date.UTC(2026, 10, 28, 12);
const HERE = machineScope();
const FOREIGN = "other-host mnt:[9]";
let n = 0;

function fresh(): NodeJS.ProcessEnv {
  const dir = join(scratch, `s${++n}`);
  return { XDG_STATE_HOME: join(dir, "state"), HOME: join(dir, "home") };
}

const lease = (worktree: string, seenMinutesAgo: number, scope = HERE) => ({
  worktreeId: worktree as WorktreeId,
  worktreeRoot: `/w/${worktree}` as AbsolutePath,
  scope,
  leaseSeenAt: NOW - seenMinutesAgo * MINUTE,
});

/** An unleased agent37 machine of `/repo` and `eu/vm`, last held by `last`, detached `minutesAgo`. */
function machine(id: string, over: Partial<MachineRecord> = {}): MachineRecord {
  return {
    provider: "agent37",
    id,
    // Distinct, as `recordMachine` replaces a record of the same worktree.
    worktreeId: `old-${id}` as WorktreeId,
    worktreeRoot: "/w/old" as AbsolutePath,
    repositoryKey: "/repo",
    destination: `node@${id}.agent37.app`,
    sshArgs: [],
    places: { node: "node", cache: ".squeal-remote" },
    capabilities: { hasGitRepository: true, sleepOnIdle: true, ephemeralHostKey: true },
    scope: HERE,
    status: "sleeping",
    createdAt: NOW - 600 * MINUTE,
    lastUsedAt: NOW - 60 * MINUTE,
    detachedAt: NOW - 60 * MINUTE,
    template: "eu/vm",
    lastWorktreeId: "old" as WorktreeId,
    lease: null,
    ...over,
  };
}

function track(env: NodeJS.ProcessEnv, ...records: MachineRecord[]): void {
  for (const record of records) recordMachine(record, env);
}

const claimant = (worktree: string, over: Partial<Claimant> = {}): Claimant => ({
  provider: "agent37",
  repositoryKey: "/repo",
  template: "eu/vm",
  worktreeId: worktree as WorktreeId,
  worktreeRoot: `/w/${worktree}` as AbsolutePath,
  ...over,
});

const claim = (
  env: NodeJS.ProcessEnv,
  who: string,
  daemonLive: (root: AbsolutePath) => Liveness = () => "unknown",
  over: Partial<Claimant> = {},
) => claimLease(claimant(who, over), { env, at: NOW, daemonLive });

/** Review 0.1.670 B1: a lease's owner, worktree `who` in `scope`. */
const owner = (who: string, scope = HERE): LeaseOwner => ({
  worktreeId: who as WorktreeId,
  scope,
});

const byId = (env: NodeJS.ProcessEnv, id: string) =>
  readMachines(env).machines.find((m) => m.id === id);

describe("a claim picks a machine of the repository and template (D15.3)", () => {
  it("prefers its own lease, then the one its worktree held last, then the newest", async () => {
    const env = fresh();
    track(
      env,
      machine("a:newest", { detachedAt: NOW - MINUTE }),
      machine("a:affine", { lastWorktreeId: "w1" as WorktreeId, detachedAt: NOW - 50 * MINUTE }),
      machine("a:oldest", { detachedAt: NOW - 90 * MINUTE }),
    );
    // No lease yet: the machine w1 held last, though another is newer.
    expect((await claim(env, "w1"))?.id).toBe("a:affine");
    // Its own lease again, before any other.
    expect((await claim(env, "w1"))?.id).toBe("a:affine");
    // Another worktree: the newest unleased one.
    expect((await claim(env, "w2"))?.id).toBe("a:newest");
    expect((await claim(env, "w3"))?.id).toBe("a:oldest");
    expect(await claim(env, "w4")).toBeNull();
  });

  it("writes the lease, lastWorktreeId, awake and the claimant's worktree in one edit", async () => {
    const env = fresh();
    track(env, machine("a:1"));
    const claimed = await claim(env, "w1");
    expect(claimed).toEqual(byId(env, "a:1"));
    expect(claimed).toMatchObject({
      status: "awake",
      lastUsedAt: NOW,
      worktreeId: "w1",
      worktreeRoot: "/w/w1",
      lastWorktreeId: "w1",
      lease: { worktreeId: "w1", worktreeRoot: "/w/w1", scope: HERE, leaseSeenAt: NOW },
    });
  });

  it("never takes another repository's, another template's, a deleting or an unshareable machine", async () => {
    const env = fresh();
    track(
      env,
      machine("a:repo", { repositoryKey: "/other" }),
      machine("a:template", { template: "us/performance" }),
      machine("a:deleting", { status: "deleting" }),
      machine("cmd:always-on", {
        provider: "command",
        template: "eu/vm",
        capabilities: { hasGitRepository: false, sleepOnIdle: false, ephemeralHostKey: false },
      }),
    );
    expect(await claim(env, "w1")).toBeNull();
    expect(await claim(env, "w1", undefined, { provider: "command" })).toBeNull();
    expect(readMachines(env).machines.every((m) => m.lease === null)).toBe(true);
  });

  it("never takes a fresh lease of another scope; takes it once 10 minutes old", async () => {
    const env = fresh();
    track(
      env,
      machine("a:fresh", { status: "awake", lease: lease("w9", 9, FOREIGN) }),
      machine("a:stale", { status: "awake", lease: lease("w8", 11, FOREIGN) }),
    );
    const asked: string[] = [];
    const claimed = await claim(env, "w1", (root) => {
      asked.push(root);
      return "absent";
    });
    expect(claimed?.id).toBe("a:stale");
    // Another scope's path is no evidence: its daemon is never read.
    expect(asked).toEqual([]);
    expect(await claim(env, "w2")).toBeNull();
    expect(byId(env, "a:fresh")?.lease?.worktreeId).toBe("w9");
  });

  it("in its own scope, takes a fresh lease whose daemon is absent; unknown keeps it until 10 minutes", async () => {
    const env = fresh();
    track(
      env,
      machine("a:absent", { status: "awake", lease: lease("gone", 1) }),
      machine("a:unknown", { status: "awake", lease: lease("unread", 1) }),
    );
    const live = (root: AbsolutePath): Liveness => (root === "/w/gone" ? "absent" : "unknown");
    expect((await claim(env, "w1", live))?.id).toBe("a:absent");
    expect(await claim(env, "w2", live)).toBeNull();
  });

  it("keeps a lease whose daemon is live past 10 minutes (row 026-45's choice)", () => {
    const clock = (live: Liveness) => ({ now: NOW, here: HERE, daemonLive: () => live });
    const old = lease("w1", 30);
    expect(leaseExpired(old, clock("alive"))).toBe(false);
    expect(leaseExpired(old, clock("unknown"))).toBe(true);
    expect(leaseExpired({ ...old, scope: FOREIGN }, clock("alive"))).toBe(true);
    expect(leaseExpired(lease("w1", 9), clock("unknown"))).toBe(false);
    expect(LEASE_TTL_MS).toBe(10 * MINUTE);
  });

  it("two claimant processes at once never both lease one machine", {
    timeout: 60_000,
  }, async () => {
    const TSX = pathToFileURL(createRequire(import.meta.url).resolve("tsx")).href;
    const CLAIMANT = resolve(import.meta.dirname, "lease-claim-entry.ts");
    const env = fresh();
    const ids = ["a:1", "a:2", "a:3", "a:4", "a:5"];
    track(env, ...ids.map((id) => machine(id)));
    const startAt = Date.now() + 3_000;
    const run = promisify(execFile);
    const claimantRun = (name: string) =>
      run(
        process.execPath,
        ["--import", TSX, CLAIMANT, env.XDG_STATE_HOME as string, name, "8", String(startAt)],
        { timeout: 50_000 },
      ).then(({ stdout }) => JSON.parse(stdout) as string[]);
    const [a, b] = await Promise.all([claimantRun("a"), claimantRun("b")]);
    const got = [...(a ?? []), ...(b ?? [])];
    expect(got.sort()).toEqual(ids);
    const holders = readMachines(env).machines.map((m) => m.lease?.worktreeId.split("-")[0]);
    expect(holders.filter((h) => h === "a")).toHaveLength(a?.length ?? 0);
    expect(holders.filter((h) => h === "b")).toHaveLength(b?.length ?? 0);
  });
});

describe("the lease's owner: the worktree in its scope (review 0.1.670 B1)", () => {
  it("never takes a fresh lease of the same worktree ID in another scope; takes it once expired", async () => {
    const env = fresh();
    // Equal paths on two hosts, or in two mount namespaces, give one worktree ID.
    track(env, machine("a:1"));
    expect((await claim(env, "w1"))?.id).toBe("a:1");
    expect(await claim(env, "w1", undefined, { scope: FOREIGN })).toBeNull();
    expect(byId(env, "a:1")?.lease).toMatchObject({ worktreeId: "w1", scope: HERE });
    // Its own scope's claim still finds its own lease first.
    expect((await claim(env, "w1"))?.id).toBe("a:1");

    const later = fresh();
    track(later, machine("a:stale", { status: "awake", lease: lease("w1", 11) }));
    const taken = await claimLease(claimant("w1", { scope: FOREIGN }), {
      env: later,
      at: NOW,
      daemonLive: () => "unknown",
    });
    expect(taken?.lease).toMatchObject({ worktreeId: "w1", scope: FOREIGN, leaseSeenAt: NOW });
  });

  it("renews only from the scope that holds the lease", async () => {
    const env = fresh();
    track(env, machine("a:mine", { status: "awake", lease: lease("w1", 5) }));
    const at = NOW + MINUTE;
    const key = { provider: "agent37", id: "a:mine" };
    expect(await renewLease(key, owner("w1", FOREIGN), { env, at })).toBe(false);
    expect(byId(env, "a:mine")?.lease?.leaseSeenAt).toBe(NOW - 5 * MINUTE);
    expect(await renewLease(key, owner("w1"), { env, at })).toBe(true);
    expect(byId(env, "a:mine")?.lease?.leaseSeenAt).toBe(at);
  });

  it("leaves the new scope's lease to it: the old scope neither renews nor releases it", async () => {
    const env = fresh();
    track(env, machine("a:1", { status: "awake", lease: lease("w1", 11) }));
    // The old scope's lease expired; the other scope's daemon of the same path took it.
    const taken = await claimLease(claimant("w1", { scope: FOREIGN }), {
      env,
      at: NOW,
      daemonLive: () => "unknown",
    });
    expect(taken?.id).toBe("a:1");
    const key = { provider: "agent37", id: "a:1" };
    expect(await renewLease(key, owner("w1"), { env, at: NOW + MINUTE })).toBe(false);
    const { released } = await releaseLease(key, owner("w1"), {
      env,
      at: NOW + MINUTE,
      status: "detached",
      cap: { keep: 1, keepHours: 8 },
      daemonLive: () => "unknown",
    });
    expect(released).toBeNull();
    expect(byId(env, "a:1")).toMatchObject({
      status: "awake",
      lease: { worktreeId: "w1", scope: FOREIGN, leaseSeenAt: NOW },
    });
  });
});

describe("the heartbeat (D15.4)", () => {
  it("renews only a lease the worktree still holds on a machine not being deleted", async () => {
    const env = fresh();
    track(
      env,
      machine("a:mine", { status: "awake", lease: lease("w1", 5) }),
      machine("a:taken", { status: "awake", lease: lease("w2", 5) }),
      machine("a:deleting", { status: "deleting", lease: lease("w1", 5) }),
    );
    const at = NOW + MINUTE;
    const renew = (id: string) => renewLease({ provider: "agent37", id }, owner("w1"), { env, at });
    expect(await renew("a:mine")).toBe(true);
    expect(await renew("a:taken")).toBe(false);
    expect(await renew("a:deleting")).toBe(false);
    expect(await renew("a:missing")).toBe(false);
    expect(byId(env, "a:mine")?.lease?.leaseSeenAt).toBe(at);
    expect(byId(env, "a:taken")?.lease?.leaseSeenAt).toBe(NOW - 5 * MINUTE);
  });
});

describe("a release and the keep cap (D15.5 to D15.7)", () => {
  const release = (
    env: NodeJS.ProcessEnv,
    id: string,
    holder: string,
    keep: number,
    keepHours = 8,
    status: "sleeping" | "detached" = "detached",
    scope = HERE,
  ) =>
    releaseLease({ provider: "agent37", id }, owner(holder, scope), {
      env,
      at: NOW,
      status,
      cap: { keep, keepHours },
      daemonLive: () => "unknown",
    });

  it("writes the machine unleased and detached, and keeps one of three unleased: the removed worktree's first, then the oldest", async () => {
    const env = fresh();
    const live = join(scratch, `live${++n}`);
    mkdirSync(live);
    track(
      env,
      machine("a:mine", {
        status: "awake",
        lease: lease("w1", 1),
        worktreeRoot: live as AbsolutePath,
      }),
      machine("a:gone", {
        worktreeRoot: join(scratch, "removed") as AbsolutePath,
        detachedAt: NOW - MINUTE,
      }),
      machine("a:old", { worktreeRoot: live as AbsolutePath, detachedAt: NOW - 120 * MINUTE }),
      machine("a:leased", { status: "awake", lease: lease("w5", 1) }),
      machine("a:template", { template: "us/vm", detachedAt: NOW - 300 * MINUTE }),
    );
    const { released, evicted } = await release(env, "a:mine", "w1", 1);
    expect(released).toMatchObject({
      id: "a:mine",
      status: "detached",
      lease: null,
      detachedAt: NOW,
    });
    expect(evicted.map((m) => [m.id, m.status])).toEqual([
      ["a:gone", "deleting"],
      ["a:old", "deleting"],
    ]);
    expect(readMachines(env).machines.map((m) => [m.id, m.status])).toEqual([
      ["a:mine", "detached"],
      ["a:gone", "deleting"],
      ["a:old", "deleting"],
      ["a:leased", "awake"],
      ["a:template", "sleeping"],
    ]);
  });

  it("keep 0 evicts every unleased machine of the group, its own included; an idle release writes sleeping", async () => {
    const env = fresh();
    track(env, machine("a:mine", { status: "awake", lease: lease("w1", 1) }), machine("a:other"));
    const { released, evicted } = await release(env, "a:mine", "w1", 0, 8, "sleeping");
    expect(released).toMatchObject({ status: "sleeping", lease: null });
    expect(evicted.map((m) => m.id).sort()).toEqual(["a:mine", "a:other"]);
  });

  it("evicts a machine unleased past keepHours though under keep; 0 never by age", async () => {
    const env = fresh();
    track(
      env,
      machine("a:mine", { status: "awake", lease: lease("w1", 1) }),
      machine("a:day", { detachedAt: NOW - 25 * 60 * MINUTE }),
    );
    expect((await release(env, "a:mine", "w1", 5, 0)).evicted).toEqual([]);
    expect((await release(env, "a:mine", "w1", 5, 24)).evicted.map((m) => m.id)).toEqual(["a:day"]);
  });

  it("releases nothing for a worktree of another scope with the same ID (review 0.1.670 B1)", async () => {
    const env = fresh();
    track(env, machine("a:mine", { status: "awake", lease: lease("w1", 1) }));
    const { released } = await release(env, "a:mine", "w1", 1, 8, "detached", FOREIGN);
    expect(released).toBeNull();
    expect(byId(env, "a:mine")).toMatchObject({ status: "awake", lease: lease("w1", 1) });
  });

  it("releases nothing for a worktree that no longer holds the lease", async () => {
    const env = fresh();
    track(env, machine("a:taken", { status: "awake", lease: lease("w2", 1) }));
    const { released, evicted } = await release(env, "a:taken", "w1", 1);
    expect([released, evicted]).toEqual([null, []]);
    expect(byId(env, "a:taken")?.lease?.worktreeId).toBe("w2");
  });
});

describe("pools of one provider, repository and template (D19.7, row 026-50)", () => {
  const clock = { now: NOW, here: HERE, daemonLive: (): Liveness => "unknown" };

  it("a claim takes only a machine of its own pool; the anonymous pool only a legacy record", async () => {
    const env = fresh();
    track(
      env,
      machine("a:legacy", { detachedAt: NOW - MINUTE }),
      machine("a:pool-a", { pool: "A", detachedAt: NOW - 30 * MINUTE }),
      machine("a:pool-b", { pool: "B", detachedAt: NOW - 2 * MINUTE }),
    );
    expect((await claim(env, "w1", undefined, { pool: "A" }))?.id).toBe("a:pool-a");
    // Pool A has no other machine: the others, newer, stay theirs; a new one is made.
    expect(await claim(env, "w2", undefined, { pool: "A" })).toBeNull();
    expect((await claim(env, "w3"))?.id).toBe("a:legacy");
    expect(await claim(env, "w4")).toBeNull();
    expect(byId(env, "a:pool-b")?.lease).toBeNull();
  });

  it("the keep cap of one pool never evicts another's machine nor a legacy one", async () => {
    const env = fresh();
    track(
      env,
      machine("a:mine", { pool: "A", lease: lease("w1", 1) }),
      machine("a:other-a", { pool: "A" }),
      machine("a:pool-b", { pool: "B" }),
      machine("a:legacy"),
    );
    const { evicted } = await releaseLease({ provider: "agent37", id: "a:mine" }, owner("w1"), {
      env,
      at: NOW,
      status: "detached",
      cap: { keep: 0, keepHours: 8 },
      daemonLive: () => "unknown",
    });
    expect(evicted.map((m) => m.id).sort()).toEqual(["a:mine", "a:other-a"]);
    expect(byId(env, "a:pool-b")?.status).toBe("sleeping");
    expect(byId(env, "a:legacy")?.status).toBe("sleeping");
    const machines = readMachines(env).machines;
    const group = { provider: "agent37", repositoryKey: "/repo", template: "eu/vm" };
    expect(
      evictions(machines, group, { keep: 0, keepHours: 0 }, clock).map((e) => e.record.id),
    ).toEqual(["a:legacy"]);
  });

  it("a legacy record is in no named pool's group, and a pooled one not in the anonymous group", () => {
    const legacy = machine("a:legacy");
    const pooled = machine("a:pool-a", { pool: "A" });
    const group = { provider: "agent37", repositoryKey: "/repo", template: "eu/vm" };
    expect(inGroup(legacy, group)).toBe(true);
    expect(inGroup(legacy, { ...group, pool: "A" })).toBe(false);
    expect(inGroup(pooled, group)).toBe(false);
    expect(inGroup(pooled, { ...group, pool: "A" })).toBe(true);
    expect(inGroup(pooled, { ...group, pool: "B" })).toBe(false);
    expect(groupOf(pooled)).toEqual({ ...group, pool: "A" });
    expect(groupOf(legacy)).toEqual(group);
  });
});
