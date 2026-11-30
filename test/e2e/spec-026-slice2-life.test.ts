import { appendFileSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { machinesPath } from "../../src/core/runner-host/remote/machines-store.js";
import {
  daemonSuite,
  diagnose,
  type FixtureRepo,
  readNotes,
  stopProcess,
} from "../daemon/helpers.js";
import { installJest } from "../helpers/jest-env.js";
import {
  type Record670,
  readMachines670,
  write670,
} from "../runner-host/remote/registry-0.1.670.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, sampleLocalHosts, served as servedIn } from "./spec-026-remote-fixture.js";
import { eventually } from "./spec-026-slice1-fixture.js";
import { configure, poolOf, slice2World } from "./spec-026-slice2-fixture.js";

/*
 * Spec 026 row 026-56, Slice 2 cases 4 to 7 (D18.4, D19.1, D20.2, D20.6,
 * D24): a dormant stack with a Jest project makes no provider call until a
 * code edit, through the composite runner under `planning: "remote"` (the
 * route that leaked on 0.1.670); a daemon bound to `local` keeps its slot
 * while idle and frees it at exit; a 0.1.670 writer's rewrite of the
 * registry keeps the live slot and pooled records, and the daemon still
 * holds its lease; and an older `remote.json` with no `pools` behaves as
 * in 0.1.670.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const CREATE = /^\/v1\/instances$/;

const settle = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

const edit = (repo: FixtureRepo, path: string, line: string) =>
  appendFileSync(join(repo.root, path), `\n${line}\n`);

async function waited(repo: FixtureRepo, path: string, why: () => string): Promise<void> {
  const ran = await cli(repo, "status", "--wait", "180000", path);
  expect(ran.out, why()).toMatch(/each with a current result/);
}

/** A Jest project `j` (spec 028 D1) beside the fixture's runners. */
const JEST_FILES = {
  "j/jest.config.js": 'module.exports = { testEnvironment: "node" };\n',
  "j/sum.js": "exports.sum = (a, b) => a + b;\n",
  "j/sum.test.js":
    'const { sum } = require("./sum");\ntest("sums", () => expect(sum(1, 2)).toBe(3));\n',
};

describe("spec 026 Slice 2 daemon life end to end (row 026-56)", { timeout: 600_000 }, () => {
  it("4. a dormant stack with a Jest project makes no provider call until a code edit (D24)", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    configure(repo, { jest: [{ name: "j", config: "j/jest.config.js" }] }, JEST_FILES);
    mkdirSync(join(repo.root, "node_modules"), { recursive: true });
    symlinkSync(join(installJest(30), "node_modules/jest"), join(repo.root, "node_modules/jest"));
    // Spec 026 D25.1: a stack with no local pool keys to the remote by default; the planning
    // line read below is this machine's key's.
    const cloud = world.cloud({ maxLeases: 2, planning: "remote", environmentMode: "match-local" });
    world.stack({ cloud }, ["cloud"]);
    const sampler = sampleLocalHosts(repo.root);
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    await settle(5_000);
    mkdirSync(join(repo.root, "docs"), { recursive: true });
    writeFileSync(join(repo.root, "docs/foo.md"), "# Foo\n");
    await cli(repo, "status", "docs/foo.md");
    await settle(2_000);
    expect(world.api.calls, `no Agent37 API call while dormant\n${why()}`).toEqual([]);
    expect(world.ssh(), "no ssh to any machine").toEqual([]);
    expect(world.slots(), "no lease while dormant").toEqual([]);
    expect(sampler.stop(), "no local runner host").toBe(0);
    expect((await poolOf(suite, repo)).remoteState, why()).toBe("dormant");
    expect((await cli(repo, "status")).out).toMatch(/^Remote: stack dormant: /m);

    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    expect(world.count("POST", CREATE), "the code edit made one machine").toBe(1);
    expect((await poolOf(suite, repo)).remotePool, why()).toBe("cloud");
    // The Jest member is on the remote route: its planning went there at the wake, not before.
    expect(readNotes(repo).join("\n"), why()).toMatch(/planning of jest go there/);
  });

  it("5. a daemon bound to local keeps its slot while idle and frees it at exit", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    world.stack({ local: { provider: "local", maxLeases: 2 }, cloud: world.cloud() }, [
      "local",
      "cloud",
    ]);
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    expect(world.slots(), "no lease before test work is owed").toEqual([]);
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    expect((await poolOf(suite, repo)).remotePool, why()).toBe("local");
    expect((await cli(repo, "status")).out).toMatch(
      /^Remote: pool local: runs are here \(lease 1 of 2\)$/m,
    );
    const [slot] = world.slots();
    expect([slot?.pool, slot?.slotIndex, slot?.worktreeId]).toEqual(["local", 0, repo.worktreeId]);
    const seen = slot?.lease?.leaseSeenAt ?? 0;

    // Idle past one 60 s heartbeat: the slot stays and its lease is renewed.
    const renewed = await eventually(
      () => (world.slots()[0]?.lease?.leaseSeenAt ?? 0) > seen,
      90_000,
    );
    expect(renewed, `${JSON.stringify(world.slots())}\n${why()}`).toBe(true);
    expect(world.slots().map((s) => s.id)).toEqual([slot?.id]);
    expect(world.api.calls, "no cloud call").toEqual([]);

    await stopProcess(daemon);
    expect(world.slots(), "freed at exit").toEqual([]);
  });

  it("6. a 0.1.670 writer rewrites the registry beside live slot and pooled records; the lease holds", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    world.stack({ cloud: world.cloud({ maxLeases: 2 }) }, ["cloud"]);
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    const path = machinesPath(repo.env);
    const before = readMachines670(path);
    const machine = before.find((m) => m.provider === "agent37");
    const slot = before.find((m) => m.provider === "slot");
    expect(machine?.pool, JSON.stringify(before)).toBe("cloud");
    expect(slot?.pool).toBe("cloud");

    // An older daemon of another repository records its own machine: the whole file rewritten.
    write670(path, (machines) => [...machines, legacyRecord()]);
    const after = readMachines670(path);
    expect(after.find((m) => m.id === slot?.id)).toEqual(slot);
    expect(after.find((m) => m.id === machine?.id)).toEqual(machine);

    const seen = slot?.lease?.leaseSeenAt ?? 0;
    const renewed = await eventually(
      () => (world.slots().find((s) => s.id === slot?.id)?.lease?.leaseSeenAt ?? 0) > seen,
      90_000,
    );
    expect(renewed, `${JSON.stringify(world.slots())}\n${why()}`).toBe(true);
    edit(repo, "src/math.ts", "export const thrice = (n: number) => n * 3;");
    await waited(repo, "src/math.ts", why);
    expect(world.count("POST", CREATE), "the same machine").toBe(1);
    const held = world.machinesOnly().find((m) => m.id === machine?.id);
    expect(held?.lease?.worktreeId).toBe(repo.worktreeId);
    expect(world.slots().map((s) => [s.id, s.worktreeId])).toEqual([[slot?.id, repo.worktreeId]]);
    expect(world.machinesOnly().some((m) => m.id === "lan-9")).toBe(true);
  });

  it("7. an old remote.json with no pools behaves as 0.1.670: no slot, no pool on the machine", async () => {
    const world = await slice2World(suite);
    const { repo } = world;
    world.lane();
    const daemon = await served(repo);
    const why = () => diagnose(repo, daemon);
    await settle(3_000);
    expect(world.api.calls, "dormant as in Slice 1").toEqual([]);
    expect((await cli(repo, "status")).out, why()).toContain(
      "tests not listed: remote dormant (starts on first code edit or squeal run)",
    );
    edit(repo, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(repo, "src/math.ts", why);
    expect(world.count("POST", CREATE)).toBe(1);
    expect(world.slots(), "a legacy entry writes no slot record").toEqual([]);
    const [machine] = world.machinesOnly();
    expect(machine?.pool, JSON.stringify(machine)).toBeUndefined();
    expect(machine?.lease?.worktreeId).toBe(repo.worktreeId);
    const status = await poolOf(suite, repo);
    expect(status.remotePool, why()).toBeUndefined();
    expect((await cli(repo, "status")).out).toMatch(/^Remote: agent37 \S+: awake; /m);
  });
});

/** A machine a 0.1.670 daemon of another repository tracks: a legacy `command` machine. */
function legacyRecord(): Record670 {
  const now = Date.now();
  return {
    provider: "command",
    id: "lan-9",
    worktreeId: "0123456789abcdef",
    worktreeRoot: "/elsewhere/other-repo",
    repositoryKey: "/elsewhere/other-repo",
    destination: "dev@lan-9",
    sshArgs: [],
    places: { node: "node", cache: ".squeal-remote" },
    capabilities: { sleepOnIdle: false },
    status: "awake",
    createdAt: now,
    lastUsedAt: now,
  };
}
