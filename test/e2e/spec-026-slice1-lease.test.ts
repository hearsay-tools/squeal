import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { changeMachinesSoon } from "../../src/core/runner-host/remote/machines-store.js";
import type { MachineLease } from "../../src/core/runner-host/remote/provider.js";
import type { AbsolutePath, EpochMs, WorktreeId } from "../../src/core/types/common.js";
import {
  daemonSuite,
  diagnose,
  type FixtureRepo,
  readNotes,
  stopProcess,
  withStore,
} from "../daemon/helpers.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import { CACHE, eventually, slice1World } from "./spec-026-slice1-fixture.js";

/*
 * Spec 026 row 026-48, Slice 1 cases 5 to 7 (D15.4, D15.5, D15.7): an idle
 * sleep releases the lease to another worktree, a fresh lease of another
 * filesystem scope is never taken until it expires, and an older
 * `remote.json` with `deleteUnusedHours` on a static `ssh` lane keeps
 * connecting at start.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const CREATE = /^\/v1\/instances$/;

const edit = (repo: FixtureRepo, path: string, line: string) =>
  appendFileSync(join(repo.root, path), `\n${line}\n`);

async function waited(repo: FixtureRepo, path: string, why: () => string): Promise<void> {
  const ran = await cli(repo, "status", "--wait", "180000", path);
  expect(ran.out, why()).toMatch(/each with a current result/);
}

/** `repo`'s stored keys and their verdicts, as the store holds them now. */
const resultsOf = (repo: FixtureRepo) =>
  withStore(repo, (store) =>
    store.testFileKeys
      .list(repo.worktreeId as WorktreeId)
      .map((row) => JSON.stringify(row))
      .sort(),
  );

/** A lease another filesystem scope wrote `ageMs` ago. */
const foreign = (ageMs: number): MachineLease => ({
  worktreeId: "0123456789abcdef" as WorktreeId,
  worktreeRoot: "/elsewhere/slice1-fixture" as AbsolutePath,
  scope: "another-host mnt:[4026531840]",
  leaseSeenAt: (Date.now() - ageMs) as EpochMs,
});

describe("spec 026 Slice 1 leases end to end (row 026-48)", { timeout: 600_000 }, () => {
  it("5. an idle sleep releases A's lease; B claims that machine; A runs again; A's results stay", async () => {
    const world = await slice1World(suite, { idleSleepMinutes: 0.05 });
    const a = world.repo;
    const b = world.worktree("wt-b");
    const daemonA = await served(a);
    const whyA = () => diagnose(a, daemonA);
    edit(a, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(a, "src/math.ts", whyA);
    const released = await eventually(() => {
      const [m] = world.machines();
      return m?.status === "sleeping" && m.lease === null;
    });
    expect(released, `${JSON.stringify(world.machines())}\n${whyA()}`).toBe(true);
    const [slept] = world.machines();
    expect(world.api.instances.get(slept?.id.split(":").at(-1) ?? "")).toBe("sleeping");
    expect((await cli(a, "status")).out, whyA()).toContain("remote machine released after");
    const before = resultsOf(a);

    const daemonB = await served(b);
    edit(b, "src/strings.ts", "export const lower = (s: string) => s.toLowerCase();");
    await waited(b, "src/strings.ts", () => diagnose(b, daemonB));
    expect(world.count("POST", CREATE), "B claimed A's machine").toBe(1);
    expect(world.machines().map((m) => [m.id, m.lastWorktreeId])).toEqual([
      [slept?.id, b.worktreeId],
    ]);
    expect(resultsOf(a), "A's stored results unchanged").toEqual(before);

    edit(a, "src/math.ts", "export const thrice = (n: number) => n * 3;");
    await waited(a, "src/math.ts", whyA);
    const all = await cli(a, "run", "--all", "--wait", "180000");
    expect(all.code, `${all.out}\n${whyA()}`).toBe(0);
    const full = await cli(a, "status", "--full");
    expect(full.out, whyA()).toMatch(/Known failures: 0; all 6 test files current/);
    expect(world.count("POST", CREATE)).toBeLessThanOrEqual(2);
    expect(world.machines().some((m) => m.lastWorktreeId === a.worktreeId)).toBe(true);
    await stopProcess(daemonB);
  });

  it("6. a fresh lease of another scope is never claimed; once 10 min old it is", async () => {
    const world = await slice1World(suite, { keep: 2 });
    const a = world.repo;
    const b = world.worktree("wt-b");
    const c = world.worktree("wt-c");
    const daemonA = await served(a);
    edit(a, "src/math.ts", "export const twice = (n: number) => n * 2;");
    await waited(a, "src/math.ts", () => diagnose(a, daemonA));
    await stopProcess(daemonA);
    const [first] = world.machines();
    expect(first?.status).toBe("detached");
    const lease = (ageMs: number) =>
      changeMachinesSoon(a.env, (machines) =>
        machines.map((m) => (m.id === first?.id ? { ...m, lease: foreign(ageMs) } : m)),
      );
    await lease(0);

    const daemonB = await served(b);
    edit(b, "src/math.ts", "export const plus = (n: number) => n + 1;");
    await waited(b, "src/math.ts", () => diagnose(b, daemonB));
    expect(world.count("POST", CREATE), "B made its own machine").toBe(2);
    const held = world.machines().find((m) => m.id === first?.id);
    expect(held?.lease?.scope, "the foreign lease stands").toBe("another-host mnt:[4026531840]");

    await lease(11 * 60_000);
    const daemonC = await served(c);
    edit(c, "src/math.ts", "export const minus = (n: number) => n - 1;");
    await waited(c, "src/math.ts", () => diagnose(c, daemonC));
    expect(world.count("POST", CREATE), "C claimed the expired one").toBe(2);
    const taken = world.machines().find((m) => m.id === first?.id);
    expect(taken?.lease?.worktreeId).toBe(c.worktreeId);
    await stopProcess(daemonB);
    await stopProcess(daemonC);
  });

  it("7. an old remote.json: deleteUnusedHours on a static ssh lane connects at start as before", async () => {
    const world = await slice1World(suite);
    const { repo } = world;
    world.rawLane({
      target: "dev@lan-box",
      node: process.execPath,
      cache: CACHE,
      whenLost: "not-run",
      deleteUnusedHours: 24,
      diskCheck: { maxWriteMs: 5_000, onSlowDisk: "warn" },
    });
    const spawned = await served(repo);
    const why = () => diagnose(repo, spawned);
    const reached = await eventually(() =>
      world.ssh().some((argv) => argv.includes("dev@lan-box")),
    );
    expect(reached, `ssh at start, before any edit\n${why()}`).toBe(true);
    const all = await cli(repo, "run", "--all", "--wait", "180000");
    expect(all.code, `${all.out}\n${why()}`).toBe(0);
    const status = (await cli(repo, "status")).out;
    expect(status).not.toContain("dormant");
    expect(status).toMatch(/^Remote: ssh dev@lan-box: awake; /m);
    const notes = readNotes(repo).join("\n");
    // Spec 026 D25.1: an old file's entry keys to the remote now, whose proof line names it.
    expect(notes).toMatch(/results keyed to remote environment; proven/);
    expect(notes).not.toMatch(/deleteUnusedHours|keepHours/);
    expect(world.api.calls).toEqual([]);
  });
});
