import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { daemonSuite, diagnose, type FixtureRepo, stopProcess } from "../daemon/helpers.js";
import { buildPluginDist } from "./spec-026-build.js";
import { cliIn, served as servedIn } from "./spec-026-remote-fixture.js";
import { stopHooks } from "./spec-026-slice1-fixture.js";
import { slice2World } from "./spec-026-slice2-fixture.js";

/*
 * Review 0.1.673 B1 and N1 (row 026-54, spec 026 D21.3, D21.4; the
 * reviewer's real-daemon reproduction): worktree A holds the one lease of
 * `local`; worktree B, edited, waits for it. Before the lease nothing in B
 * completes or reads as listed: `run --all --wait` and `run tests --wait`
 * answer at once with no verdict (exit 3) naming the wait, no full-suite
 * checkpoint is stored and the header keeps the lease wait; the named wait
 * and Stop name it too. Once A's daemon exits, B binds and the request it
 * owes covers the real tests, with no new edit.
 */

const suite = daemonSuite({}, buildPluginDist);
const served = (repo: FixtureRepo) => servedIn(suite, repo);
const cli = (repo: FixtureRepo, ...args: string[]) => cliIn(suite, repo, ...args);
const WAIT = /waiting for (a )?lease/;

interface Json {
  readonly fullSuite?: { readonly lastCompletedRevision: number | null };
  readonly testFilesListed?: boolean;
  readonly remoteState?: string;
  readonly remoteLeaseWait?: string;
  readonly remotePool?: string;
}

async function json(repo: FixtureRepo): Promise<Json> {
  return JSON.parse((await cli(repo, "status", "--json")).stdout) as Json;
}

describe("a worktree waiting for a lease end to end (review 0.1.673)", { timeout: 600_000 }, () => {
  it("answers every request at once with no verdict, stores no completion, and runs the owed request once the lease is free", async () => {
    const world = await slice2World(suite);
    const a = world.repo;
    const b = world.worktree("b");
    world.stack({ local: { provider: "local", maxLeases: 1 } }, ["local"]);
    const da = await served(a);
    const db = await served(b);
    const why = () => diagnose(b, db);
    // Spec 026 D28 (Part 5): B, clean and dormant, lists its tests on this machine before any edit.
    await expect
      .poll(async () => (await json(b)).testFilesListed, { timeout: 60_000, interval: 250 })
      .toBe(true);

    appendFileSync(join(a.root, "src/math.ts"), "\nexport const twice = (n: number) => 2 * n;\n");
    expect((await cli(a, "status", "--wait", "180000", "src/math.ts")).out).toMatch(
      /each with a current result/,
    );

    appendFileSync(join(b.root, "src/math.ts"), "\nexport const thrice = (n: number) => 3 * n;\n");
    let started = Date.now();
    const named = await cli(b, "status", "--wait", "180000", "src/math.ts");
    expect(Date.now() - started, why()).toBeLessThan(15_000);
    expect(named.out, why()).toMatch(WAIT);

    // Overlapping wakes: named reads and requests at once.
    started = Date.now();
    const [all, forced, group, again] = await Promise.all([
      cli(b, "run", "--all", "--wait", "10000"),
      cli(b, "run", "--all", "--force", "--wait", "10000"),
      cli(b, "run", "tests", "--wait", "10000"),
      cli(b, "status", "--wait", "60000", "src/math.ts"),
    ]);
    expect(Date.now() - started, "each answers at once").toBeLessThan(8_000);
    for (const answer of [all, forced, group]) {
      expect(answer.code, `${answer.out}\n${why()}`).toBe(3);
      expect(answer.out).toMatch(WAIT);
      expect(answer.out).not.toMatch(/completed at revision|0 test files/);
    }
    expect(again.out).toMatch(WAIT);
    const stops = await stopHooks(suite, b);
    expect(stops.map((s) => s.code)).toEqual([0, 0]);
    expect(stops.map((s) => s.stdout).join("\n")).not.toMatch(/first code edit/);

    const before = await json(b);
    expect(before.fullSuite?.lastCompletedRevision ?? null, "no false completion").toBeNull();
    // D29.2: listed by the local listing, and still no completion over files no pool confirmed.
    expect(before.testFilesListed, "listed by the local listing").toBe(true);
    expect(before.remoteState).toBe("dormant");
    expect(before.remoteLeaseWait).toBe("local 1/1");
    expect((await cli(b, "status")).out).not.toMatch(/listed no test files/);

    // A's daemon exits: B binds and its owed run --all covers the real tests, with no new edit.
    await stopProcess(da);
    await expect
      .poll(async () => (await json(b)).fullSuite?.lastCompletedRevision ?? null, {
        timeout: 120_000,
        interval: 500,
      })
      .not.toBeNull();
    const after = await json(b);
    expect(after.remotePool).toBe("local");
    expect(after.testFilesListed).toBe(true);
    expect(after.remoteLeaseWait).toBeUndefined();
    expect((await cli(b, "status", "src/math.ts")).out, why()).toMatch(
      /each with a current result/,
    );
    expect(world.slots().map((s) => s.worktreeId)).toEqual([b.worktreeId]);
  });
});
