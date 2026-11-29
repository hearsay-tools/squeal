import { mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, onTestFinished } from "vitest";
import { slotTreeDir } from "../../../src/core/runner-host/remote/connect.js";
import { createDaemonRemote } from "../../../src/core/runner-host/remote/daemon-lane.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { POLICY, REPORT } from "../fake-channel.js";
import { lan, type StackRepo, stackRepo, until } from "./pool-router-fixture.js";
import { fake, servedHosts, VERSION } from "./share-fixture.js";

/*
 * Row 026-55 (spec 026 D22): on an `ssh` pool with `maxLeases`, each lease
 * starts its hosts on the tree of its slot, `repo-<hash>-slot-<index>`, the
 * index the one of the daemon's slot record. With no `maxLeases`, and for
 * a legacy entry, the provider names no tree: the per-worktree directory.
 */

const scratch = realpathSync(mkdtempSync(join(tmpdir(), "squeal-slot-tree-")));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const CACHE = ".squeal-remote";
/** The fake Agent37 instance's Node: no pool here is agent37, so none reads it. */
const NO_AGENT37 = "v0.0.0";

/** A daemon's remote at `root`; `trees` gets the tree each host started on (`undefined`: none named). */
function daemon(repo: StackRepo, root: string) {
  const trees: (string | undefined)[] = [];
  const remoteRoot = join(root, "..", `${root.split("/").at(-1)}-remote`);
  mkdirSync(remoteRoot, { recursive: true });
  const serve = servedHosts(root, remoteRoot, () => async (files) => ({
    ...REPORT,
    completedFiles: [...files],
  }));
  const remote = createDaemonRemote({
    root,
    commonDir: join(repo.main, ".git"),
    version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(root, "squeal.mjs") },
    policy: () => DEFAULT_POLICY,
    note: () => {},
    lastNote: () => undefined,
    log: () => {},
    env: repo.env,
    daemonLive: () => "alive",
    startHost: async (options) => {
      trees.push(options.places.tree);
      return serve(options);
    },
  });
  expect(remote).not.toBeNull();
  if (remote === null) throw new Error("no remote");
  const made: RunnerAdapter[] = [];
  onTestFinished(async () => {
    remote.beginExit();
    for (const runner of made) await runner.close();
    await remote.release();
  });
  const local = fake("vitest", async (files) => ({ ...REPORT, completedFiles: [...files] }));
  made.push(
    remote.wrap({
      runner: "vitest",
      local,
      start: { options: { childEnv: {} }, policy: () => POLICY },
    }),
  );
  remote.dormancy.wake();
  return { remote, trees };
}

const capped = { lan: lan("lan-box", { maxLeases: 2, cache: CACHE }) };

describe("one remote tree per slot on a capped ssh pool (row 026-55, D22)", {
  timeout: 30_000,
}, () => {
  it("two worktrees bound to one pool use slot 0 and slot 1", async () => {
    const repo = await stackRepo(scratch, NO_AGENT37);
    repo.settings(capped, { stack: ["lan"] });
    const a = daemon(repo, repo.main);
    await until(() => a.trees.length === 1);
    const b = daemon(repo, repo.worktree("w2"));
    await until(() => b.trees.length === 1);
    expect(a.trees).toEqual([slotTreeDir(CACHE, repo.main, 0)]);
    expect(b.trees).toEqual([slotTreeDir(CACHE, repo.main, 1)]);
    expect(a.trees[0]).toMatch(/^\.squeal-remote\/squeal\/trees\/repo-[0-9a-f]{16}-slot-0$/);
  });

  it("a third worktree takes the freed slot's tree", async () => {
    const repo = await stackRepo(scratch, NO_AGENT37);
    repo.settings(capped, { stack: ["lan"] });
    const a = daemon(repo, repo.main);
    await until(() => a.trees.length === 1);
    const b = daemon(repo, repo.worktree("w2"));
    await until(() => b.trees.length === 1);
    a.remote.beginExit();
    await a.remote.release();
    const c = daemon(repo, repo.worktree("w3"));
    await until(() => c.trees.length === 1);
    expect(c.trees).toEqual([slotTreeDir(CACHE, repo.main, 0)]);
    expect(
      repo
        .slots()
        .map((s) => s.slotIndex)
        .sort(),
    ).toEqual([0, 1]);
  });

  it("an uncapped ssh pool and a legacy entry name no tree: the per-worktree directory", async () => {
    const repo = await stackRepo(scratch, NO_AGENT37);
    repo.settings({ lan: lan("lan-box", { cache: CACHE }) }, { stack: ["lan"] });
    const pooled = daemon(repo, repo.main);
    await until(() => pooled.trees.length === 1);
    expect(pooled.trees).toEqual([undefined]);

    const legacy = await stackRepo(scratch, NO_AGENT37);
    legacy.settings({}, lan("lan-box", { cache: CACHE }));
    const old = daemon(legacy, legacy.main);
    await until(() => old.trees.length === 1);
    expect(old.trees).toEqual([undefined]);
  });
});
