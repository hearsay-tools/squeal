import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from "vitest";
import { squealVersion } from "../../../src/core/daemon/version.js";
import { worktreeIdOfRealPath } from "../../../src/core/fs/git-layout.js";
import type { RemotePlaces } from "../../../src/core/runner-host/remote/bundle.js";
import {
  isSlotTree,
  repositoryTreeDir,
  slotTreeDir,
  startRemoteHost,
  treeDir,
} from "../../../src/core/runner-host/remote/connect.js";
import type { RunnerAdapter } from "../../../src/core/types/runner.js";
import { SLOW } from "../../daemon/helpers.js";
import { buildBundle, fakeSsh, gitFixture, scratchDir } from "./helpers.js";

/*
 * Spec 026 D16 (row 026-47): on a shareable machine the worktrees of one
 * repository use one tree in turn (`places.tree`); on an `ssh` machine each
 * worktree keeps its own. When worktree B attaches the tree A left, what
 * A's runs left there is gone before B's host lists a test file.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-handover-"));
let cli = "";
beforeAll(async () => {
  cli = await buildBundle(join(scratch, "dist"));
}, SLOW.timeout);
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const CACHE = ".cache";
const STATIC: RemotePlaces = { node: process.execPath, cache: CACHE };

function remote(): { home: string; ssh: string } {
  const home = join(scratchDir, `remote-home-${randomUUID()}`);
  onTestFinished(() => rmSync(home, { recursive: true, force: true }));
  return { home, ssh: fakeSsh(join(home, ".bin"), home) };
}

function worktree(): string {
  const root = gitFixture("basic");
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

async function connect(root: string, ssh: string, places: RemotePlaces): Promise<RunnerAdapter> {
  const { adapter } = await startRemoteHost({
    target: { destination: "shared-box", ssh },
    places,
    launch: { execPath: process.execPath, execArgv: [], cli },
    version: squealVersion(),
    root,
    runner: "vitest",
    options: { childEnv: {} },
    policy: () => ({
      observe: false,
      exclude: [],
      excludeProjects: [],
      coverage: false,
      coverageChildren: false,
    }),
  });
  onTestFinished(() => adapter.close());
  return adapter;
}

describe("the remote tree directory (row 026-47, D16.1)", () => {
  it("is one per repository with places.tree, one per worktree without", () => {
    const shared = { ...STATIC, tree: repositoryTreeDir(CACHE, "git@example.com:o/r.git") };
    expect(treeDir(shared, "/w/a")).toBe(treeDir(shared, "/w/b"));
    expect(treeDir(shared, "/w/a")).toMatch(/^\.cache\/squeal\/trees\/repo-[0-9a-f]{16}$/);
    expect(repositoryTreeDir(CACHE, "other")).not.toBe(shared.tree);
    expect(treeDir(STATIC, "/w/a")).not.toBe(treeDir(STATIC, "/w/b"));
  });
});

describe("a shareable machine's tree handed to another worktree (row 026-47, D16.4)", SLOW, () => {
  it("is gone of A's test-made files before B lists, and B's owner is recorded", async () => {
    const { home, ssh } = remote();
    const places = { ...STATIC, tree: repositoryTreeDir(CACHE, "the-repo") };
    const tree = join(home, places.tree);
    // An older machine's per-worktree tree: gone at the first attach in the new layout.
    const older = join(home, CACHE, "squeal/trees/0123456789abcdef/root");
    mkdirSync(older, { recursive: true });

    const a = worktree();
    const first = await connect(a, ssh, places);
    expect(existsSync(older)).toBe(false);
    // What A's runs left: a test file a test wrote, coverage output, a cache in node_modules.
    const leave = (path: string) => {
      mkdirSync(dirname(join(tree, "root", path)), { recursive: true });
      writeFileSync(join(tree, "root", path), "export {};\n");
    };
    leave("test/made-by-a.test.ts");
    leave("coverage/coverage-final.json");
    leave("node_modules/.cache/x.js");
    await first.close();
    // A's own next connect keeps them: its listing finds the file a test wrote.
    const again = await connect(a, ssh, places);
    expect((await again.testFiles()).map((f) => f.path)).toContain("test/made-by-a.test.ts");
    await again.close();

    const b = worktree();
    const second = await connect(b, ssh, places);
    expect((await second.testFiles()).map((f) => f.path)).not.toContain("test/made-by-a.test.ts");
    expect(existsSync(join(tree, "root/coverage"))).toBe(false);
    expect(existsSync(join(tree, "root/node_modules/.cache/x.js"))).toBe(true);
    expect(JSON.parse(readFileSync(join(tree, "owner.json"), "utf8"))).toEqual({
      worktreeId: worktreeIdOfRealPath(b),
      mark: expect.stringMatching(/^[0-9a-f]{16}$/),
    });
  });

  it("keeps each worktree's own tree on an ssh machine", async () => {
    const { home, ssh } = remote();
    const a = worktree();
    const b = worktree();
    await (await connect(a, ssh, STATIC)).close();
    await connect(b, ssh, STATIC);
    for (const root of [a, b]) {
      const dir = join(home, treeDir(STATIC, root));
      expect(JSON.parse(readFileSync(join(dir, "owner.json"), "utf8"))).toEqual({
        worktreeId: worktreeIdOfRealPath(root),
        mark: expect.stringMatching(/^[0-9a-f]{16}$/),
      });
    }
  });
});

describe("a slot's tree on a capped ssh pool (row 026-55, D22)", SLOW, () => {
  it("is named by the slot, apart from the repository's tree", () => {
    const tree = slotTreeDir(CACHE, "the-repo", 1);
    expect(tree).toBe(`${repositoryTreeDir(CACHE, "the-repo")}-slot-1`);
    expect(isSlotTree(tree)).toBe(true);
    expect(isSlotTree(repositoryTreeDir(CACHE, "the-repo"))).toBe(false);
    expect(isSlotTree(treeDir(STATIC, "/w/a"))).toBe(false);
  });

  it("keeps its sibling slots, cleans for another worktree, and not for its own again", async () => {
    const { home, ssh } = remote();
    const slot0 = { ...STATIC, tree: slotTreeDir(CACHE, "the-repo", 0) };
    const slot1 = { ...STATIC, tree: slotTreeDir(CACHE, "the-repo", 1) };
    const tree = join(home, slot0.tree);
    const a = worktree();
    const b = worktree();
    await (await connect(b, ssh, slot1)).close();
    await connect(a, ssh, slot0);
    // D22: the sibling slot is another worktree's in use; no attach removes it.
    expect(existsSync(join(home, slot1.tree, "owner.json"))).toBe(true);
    const leave = (path: string) => {
      mkdirSync(dirname(join(tree, "root", path)), { recursive: true });
      writeFileSync(join(tree, "root", path), "export {};\n");
    };
    leave("test/made-by-a.test.ts");
    leave("node_modules/.cache/x.js");
    mkdirSync(join(tree, "root/.git"), { recursive: true });
    writeFileSync(join(tree, "root/.git/HEAD"), "ref: refs/heads/main\n");

    // A takes its own slot again: nothing is cleaned.
    const again = await connect(a, ssh, slot0);
    expect((await again.testFiles()).map((f) => f.path)).toContain("test/made-by-a.test.ts");
    await again.close();

    // C takes the slot A freed: A's leftovers go, `node_modules` and `.git` stay.
    const c = worktree();
    const third = await connect(c, ssh, slot0);
    expect((await third.testFiles()).map((f) => f.path)).not.toContain("test/made-by-a.test.ts");
    expect(existsSync(join(tree, "root/test/made-by-a.test.ts"))).toBe(false);
    expect(existsSync(join(tree, "root/node_modules/.cache/x.js"))).toBe(true);
    expect(existsSync(join(tree, "root/.git/HEAD"))).toBe(true);
    expect(JSON.parse(readFileSync(join(tree, "owner.json"), "utf8"))).toEqual({
      worktreeId: worktreeIdOfRealPath(c),
      mark: expect.stringMatching(/^[0-9a-f]{16}$/),
    });
    expect(existsSync(join(home, slot1.tree, "owner.json"))).toBe(true);
  });
});
