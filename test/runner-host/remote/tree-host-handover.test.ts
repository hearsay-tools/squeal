import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import {
  packFiles,
  type TreeEntry,
  treeBlob,
} from "../../../src/core/runner-host/remote/tree-wire.js";

/*
 * Spec 026 D16.4 (row 026-47): worktrees of one repository hold its one
 * tree on a shareable machine in turn. When the tree's recorded owner is
 * another worktree, the host removes what that owner left under `root/`
 * (never `.git`, never `node_modules`), empties `tmp/` and `runs/`, keeps
 * in its record only files on disk as written, and drops the install's
 * record when it removed anything, so the install runs again. The same
 * owner's attach removes nothing.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tree-handover-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "aaaa0000aaaa0000";
const B = "bbbb1111bbbb1111";

let n = 0;
/** A tree under `trees/` with a fake `npm` that counts its installs in `../installs`. */
function host(name = `t${++n}`) {
  const trees = join(scratch, `m${n}`, "squeal", "trees");
  const root = join(trees, name, "root");
  mkdirSync(root, { recursive: true });
  const bin = join(scratch, `npm${n}`);
  mkdirSync(bin, { recursive: true });
  writeFileSync(
    join(bin, "npm"),
    '#!/bin/sh\necho "npm $*" >> ../installs\nmkdir -p node_modules\necho installed\n',
  );
  chmodSync(join(bin, "npm"), 0o755);
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}` };
  const make = () => createTreeHost(root, () => {}, env);
  const installs = () => {
    try {
      return readFileSync(join(root, "../installs"), "utf8").trim().split("\n").length;
    } catch {
      return 0;
    }
  };
  return { trees, root, state: dirname(root), make, installs };
}

const entry = (path: string, text: string): TreeEntry => ({
  path,
  blob: treeBlob(Buffer.from(text)),
});

/** Brings `tree` to `files` as a daemon's first connect does: `tree`, then the writes of what it lacks. */
async function attach(
  tree: ReturnType<typeof createTreeHost>,
  files: Record<string, string>,
  worktreeId: string,
  sole = false,
): Promise<readonly string[]> {
  const entries = Object.entries(files).map(([path, text]) => entry(path, text));
  const { missing } = await tree.tree(entries, { worktreeId, ...(sole ? { sole } : {}) });
  const sent = missing.map((path) => ({
    entry: entry(path, files[path] as string),
    bytes: Buffer.from(files[path] as string),
  }));
  if (sent.length > 0) await tree.write({ ...(await packFiles(sent)), removed: [] });
  return missing;
}

const A_FILES = {
  "package.json": "{}",
  "package-lock.json": "{}",
  "src/a.ts": "a\n",
  "test/a.test.ts": "test a\n",
};

/** What worktree A's runs leave beside its files: a test's file, caches, temp and run logs. */
function leaveLeftovers(t: ReturnType<typeof host>) {
  const put = (at: string, text = "x") => {
    mkdirSync(dirname(at), { recursive: true });
    writeFileSync(at, text);
  };
  put(join(t.root, "test/made-by-a.test.ts"), "a test A's test wrote");
  put(join(t.root, "coverage/coverage-final.json"));
  put(join(t.root, ".pytest_cache/v/cache"));
  put(join(t.root, "src/.vite/deps.json"));
  put(join(t.root, "node_modules/dep/index.js"));
  put(join(t.root, "packages/web/node_modules/dep/index.js"));
  put(join(t.root, ".git/HEAD"), "ref: refs/heads/a\n");
  put(join(t.state, "tmp/vitest-1/x"));
  put(join(t.state, "tmp/coverage/coverage-1.json"));
  put(join(t.state, "runs/999999999-ended/log.txt"));
}

describe("a tree handed to another worktree (row 026-47, D16.4)", () => {
  it("removes A's leftovers before B lists or runs, keeps .git and node_modules, and installs again", async () => {
    const t = host();
    const tree = t.make();
    expect(await attach(tree, A_FILES, A)).toHaveLength(4);
    expect(await tree.install()).toMatchObject({ ran: true });
    leaveLeftovers(t);

    const b = t.make();
    const missing = await attach(b, { ...A_FILES, "src/a.ts": "b\n", "src/b.ts": "b only\n" }, B);
    // Only what B's tree differs in is sent: the rest stays warm.
    expect(missing).toEqual(["src/a.ts", "src/b.ts"]);
    for (const gone of ["test/made-by-a.test.ts", "coverage", ".pytest_cache", "src/.vite"])
      expect(existsSync(join(t.root, gone)), gone).toBe(false);
    for (const kept of [
      "node_modules/dep/index.js",
      "packages/web/node_modules/dep/index.js",
      ".git/HEAD",
      "test/a.test.ts",
    ])
      expect(existsSync(join(t.root, kept)), kept).toBe(true);
    expect(readdirSync(join(t.state, "tmp"))).toEqual(["coverage"]);
    expect(readdirSync(join(t.state, "tmp/coverage"))).toEqual([]);
    expect(readdirSync(join(t.state, "runs"))).toEqual([]);
    expect(JSON.parse(readFileSync(join(t.state, "owner.json"), "utf8"))).toEqual({
      worktreeId: B,
      mark: expect.stringMatching(/^[0-9a-f]{16}$/),
    });
    // `installed.json` dropped: a frozen-lockfile install over the warm `node_modules`.
    expect(existsSync(join(t.state, "installed.json"))).toBe(false);
    expect(await b.install()).toMatchObject({ ran: true });
    expect(t.installs()).toBe(2);
  });

  it("sends again a file A's test changed in place, though its entry is the same", async () => {
    const t = host();
    await attach(t.make(), A_FILES, A);
    writeFileSync(join(t.root, "src/a.ts"), "changed by a test of A\n");
    const missing = await attach(t.make(), A_FILES, B);
    expect(missing).toEqual(["src/a.ts"]);
    expect(readFileSync(join(t.root, "src/a.ts"), "utf8")).toBe("a\n");
  });

  it("removes nothing at the same owner's attach, and keeps the install", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, A_FILES, A);
    await tree.install();
    leaveLeftovers(t);
    expect(await attach(t.make(), A_FILES, A)).toEqual([]);
    for (const kept of ["test/made-by-a.test.ts", "coverage/coverage-final.json"])
      expect(existsSync(join(t.root, kept)), kept).toBe(true);
    expect(readdirSync(join(t.state, "runs"))).toEqual(["999999999-ended"]);
    expect(existsSync(join(t.state, "installed.json"))).toBe(true);
    expect(await t.make().install()).toEqual({ ran: false, command: null });
  });

  it("removes nothing at a tree's first attach, and records its owner", async () => {
    const t = host();
    mkdirSync(join(t.root, ".git"), { recursive: true });
    writeFileSync(join(t.root, ".git/HEAD"), "ref: refs/heads/main\n");
    writeFileSync(join(t.root, "stray"), "x");
    await attach(t.make(), A_FILES, A);
    expect(existsSync(join(t.root, "stray"))).toBe(true);
    expect(JSON.parse(readFileSync(join(t.state, "owner.json"), "utf8"))).toEqual({
      worktreeId: A,
      mark: expect.stringMatching(/^[0-9a-f]{16}$/),
    });
  });

  it("keeps the installed record when the hand-over removed nothing", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, A_FILES, A);
    await tree.install();
    await attach(t.make(), A_FILES, B);
    expect(existsSync(join(t.state, "installed.json"))).toBe(true);
    expect(await t.make().install()).toEqual({ ran: false, command: null });
  });

  it("keeps a running host's run directory", async () => {
    const t = host();
    await attach(t.make(), A_FILES, A);
    mkdirSync(join(t.state, `runs/${process.pid}-live`), { recursive: true });
    mkdirSync(join(t.state, "runs/999999999-ended"), { recursive: true });
    await attach(t.make(), A_FILES, B);
    expect(readdirSync(join(t.state, "runs"))).toEqual([`${process.pid}-live`]);
  });
});

describe("the only tree of a shareable machine (row 026-47, D16.1)", () => {
  it("removes the other trees at its first attach, and none on an ssh machine's", async () => {
    const t = host("repo-0123456789abcdef");
    const old = join(t.trees, "9f8e7d6c5b4a3210", "root");
    mkdirSync(old, { recursive: true });
    writeFileSync(join(old, "a"), "an older machine's tree");
    await attach(t.make(), A_FILES, A);
    expect(existsSync(old)).toBe(true);
    await attach(t.make(), A_FILES, B, true);
    expect(readdirSync(t.trees)).toEqual(["repo-0123456789abcdef"]);
  });

  it("removes them at the first attach of a new tree, before any owner", async () => {
    const t = host("repo-fedcba9876543210");
    mkdirSync(join(t.trees, "0000111122223333", "root"), { recursive: true });
    await attach(t.make(), A_FILES, A, true);
    expect(readdirSync(t.trees)).toEqual(["repo-fedcba9876543210"]);
  });
});
