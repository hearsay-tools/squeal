import { appendFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { repositoryTreeDir } from "../../src/core/runner-host/remote/connect.js";
import {
  daemonSuite,
  diagnose,
  type FixtureRepo,
  readNotes,
  type SpawnedProcess,
  stopProcess,
} from "../daemon/helpers.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import {
  CACHE,
  hostOf,
  instanceOf,
  ORIGIN,
  slice1World,
  treesOn,
} from "./spec-026-slice1-fixture.js";

/*
 * Spec 026 row 026-48, Slice 1 cases 3 and 4 (D15.6, D15.7, D16): one
 * machine handed from worktree A to worktree B of one repository, with the
 * switch cleanup, and the keep cap at the exit of three worktrees.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const CREATE = /^\/v1\/instances$/;
const DELETE = /^\/v1\/instances\/[a-z0-9]+$/;

/**
 * A test that finds no file another worktree's test left in the tree, then
 * leaves two: a test file the next listing would name, and a `coverage/`.
 */
const HANDOFF = [
  'import { existsSync, mkdirSync, writeFileSync } from "node:fs";',
  'import { expect, it } from "vitest";',
  "",
  'const at = (path: string) => new URL("../" + path, import.meta.url);',
  "",
  'it("finds the tree as its worktree left it", () => {',
  '  expect(existsSync(at("test/leftover.test.ts"))).toBe(false);',
  '  writeFileSync(at("test/leftover.test.ts"), \'import { it } from "vitest";\\nit("is left", () => {});\\n\');',
  '  mkdirSync(at("coverage"), { recursive: true });',
  '  writeFileSync(at("coverage/lcov.info"), "TN:\\n");',
  "});",
  "",
].join("\n");

const edit = (repo: FixtureRepo, path: string, line: string) =>
  appendFileSync(join(repo.root, path), `\n${line}\n`);

describe("spec 026 Slice 1 shared machines end to end (row 026-48)", { timeout: 600_000 }, () => {
  it("3. hands A's machine to B: A's leftovers are gone, B's run is proven, one tree, no second create", async () => {
    const world = await slice1World(suite, {}, { "test/handoff.test.ts": HANDOFF });
    const a = world.repo;
    const b = world.worktree("wt-b");
    let spawned = await served(a);
    edit(a, "src/math.ts", "export const twice = (n: number) => n * 2;");
    const ran = await cli(a, "status", "--wait", "180000", "src/math.ts");
    expect(ran.out, diagnose(a, spawned)).toMatch(/each with a current result/);
    const settledA = await cli(a, "run", "--all", "--wait", "180000");
    expect(settledA.code, `${settledA.out}\n${diagnose(a, spawned)}`).toBe(0);
    await stopProcess(spawned);
    const [record] = world.machines();
    expect(record?.status).toBe("detached");
    const home = hostOf(world, instanceOf(record ?? { id: "" }));
    const tree = join(home, repositoryTreeDir(CACHE, ORIGIN), "root");
    expect(existsSync(join(tree, "test/leftover.test.ts")), "A's test wrote it").toBe(true);
    expect(existsSync(join(tree, "coverage/lcov.info"))).toBe(true);

    spawned = await served(b);
    edit(b, "src/strings.ts", "export const lower = (s: string) => s.toLowerCase();");
    const woke = await cli(b, "status", "--wait", "180000", "src/strings.ts");
    expect(woke.out, diagnose(b, spawned)).toMatch(/each with a current result/);
    const full = await cli(b, "status", "--full");
    expect(full.out, diagnose(b, spawned)).toMatch(/all 7 test files current/);
    expect(existsSync(join(tree, "test/leftover.test.ts")), "cleaned before B listed").toBe(false);
    expect(existsSync(join(tree, "coverage"))).toBe(false);
    const notes = readNotes(b).join("\n");
    // Spec 026 D25.1: the legacy entry keys to the remote, whose proof line names it.
    expect(notes).toMatch(/results keyed to remote environment; proven/);
    expect(notes).not.toMatch(/exists only on the remote/);
    expect(treesOn(home), "one tree directory").toHaveLength(1);
    expect(world.count("POST", CREATE), "no second create").toBe(1);
    const [claimed] = world.machines();
    expect(claimed?.id).toBe(record?.id);
    expect(claimed?.lease?.worktreeId).toBe(b.worktreeId);
    expect(claimed?.lastWorktreeId).toBe(b.worktreeId);
  });

  for (const [keep, deletes] of [
    [1, 2],
    [0, 3],
  ] as const) {
    it(`4. three worktrees exit with keep ${keep}: ${deletes} deletes at exit`, async () => {
      const world = await slice1World(suite, { keep });
      const repos = [world.repo, world.worktree("wt-b"), world.worktree("wt-c")];
      const daemons: SpawnedProcess[] = [];
      for (const repo of repos) daemons.push(await served(repo));
      await Promise.all(
        repos.map(async (repo, i) => {
          edit(repo, "src/math.ts", `export const plus${i} = (n: number) => n + ${i};`);
          const ran = await cli(repo, "status", "--wait", "180000", "src/math.ts");
          expect(ran.out, diagnose(repo, daemons[i])).toMatch(/each with a current result/);
        }),
      );
      expect(world.count("POST", CREATE), "one machine each").toBe(3);
      expect(new Set(world.machines().map((m) => m.lease?.worktreeId)).size).toBe(3);
      for (const daemon of daemons) await stopProcess(daemon);
      expect(world.count("DELETE", DELETE), "deletes at exit").toBe(deletes);
      const left = world.machines();
      expect(left.map((m) => m.status)).toEqual(keep === 1 ? ["detached"] : []);
      expect(left.every((m) => m.lease == null)).toBe(true);
      expect(world.api.instances.size).toBe(3 - deletes);
    });
  }
});
