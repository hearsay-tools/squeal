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
import { HostEnds } from "../../../src/core/runner-host/protocol.js";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import {
  handOver,
  holds,
  markDirty,
  sweepDirty,
} from "../../../src/core/runner-host/remote/tree-owner.js";
import {
  packFiles,
  type TreeEntry,
  treeBlob,
} from "../../../src/core/runner-host/remote/tree-wire.js";

/*
 * Spec 030 D4 (row 030-02): a `squeal exec` on a remote tree marks
 * `owner.json` `dirty` before its command runs, and its end sweeps what the
 * command left and clears the mark. The mark never ends the daemon's hold. A
 * command killed before its end leaves the mark, and the same worktree's
 * next attach sweeps then. Neither sweep drops the install's record.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tree-dirty-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "aaaa0000aaaa0000";
const B = "bbbb1111bbbb1111";
const MARK_HEX = /^[0-9a-f]{16}$/;

const entry = (path: string, text: string): TreeEntry => ({
  path,
  blob: treeBlob(Buffer.from(text)),
});

let n = 0;
/** A tree with a fake `npm` that counts its installs and writes `node_modules/dep`. */
function host() {
  const dir = join(scratch, `m${++n}`);
  const root = join(dir, "squeal", "trees", "repo-0123456789abcdef", "root");
  const state = dirname(root);
  mkdirSync(join(root, ".git"), { recursive: true });
  writeFileSync(join(root, ".git/HEAD"), "ref: refs/heads/main\n");
  const bin = join(dir, "bin");
  mkdirSync(bin, { recursive: true });
  const ran = join(dir, "npm-ran");
  writeFileSync(
    join(bin, "npm"),
    `#!/bin/sh\necho ran >> ${JSON.stringify(ran)}\nmkdir -p node_modules/dep\necho dep > node_modules/dep/index.js\n`,
  );
  chmodSync(join(bin, "npm"), 0o755);
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}` };
  const make = () => createTreeHost(root, () => {}, env);
  const installs = () =>
    existsSync(ran) ? readFileSync(ran, "utf8").trim().split("\n").length : 0;
  const owner = () =>
    JSON.parse(readFileSync(join(state, "owner.json"), "utf8")) as Record<string, unknown>;
  return { root, state, env, make, installs, owner };
}

/** A daemon's connect: `tree` with the owner, then the writes of what it lacks. */
async function attach(
  tree: ReturnType<typeof createTreeHost>,
  files: Record<string, string>,
  worktreeId = A,
): Promise<readonly string[]> {
  const entries = Object.entries(files).map(([path, text]) => entry(path, text));
  const { missing } = await tree.tree(entries, { worktreeId });
  const sent = missing.map((path) => ({
    entry: entry(path, files[path] as string),
    bytes: Buffer.from(files[path] as string),
  }));
  if (sent.length > 0) await tree.write({ ...(await packFiles(sent)), removed: [] });
  return missing;
}

const FILES = {
  "package.json": "{}",
  "package-lock.json": "{}",
  "src/a.ts": "a\n",
  "test/a.test.ts": "test a\n",
};

/** What a manual command leaves: a generated test, coverage, test results, temp files. */
function leaveLeftovers(t: ReturnType<typeof host>) {
  const put = (at: string, text = "x") => {
    mkdirSync(dirname(at), { recursive: true });
    writeFileSync(at, text);
  };
  put(join(t.root, "test/generated.test.ts"), "made by the command");
  put(join(t.root, "coverage/coverage-final.json"));
  put(join(t.root, "test-results/junit.xml"));
  put(join(t.state, "tmp/vitest-1/x"));
  put(join(t.state, "tmp/coverage/coverage-1/skip.json"));
}

function expectSwept(t: ReturnType<typeof host>) {
  for (const gone of ["test/generated.test.ts", "coverage", "test-results"])
    expect(existsSync(join(t.root, gone)), gone).toBe(false);
  for (const kept of ["node_modules/dep/index.js", ".git/HEAD", "src/a.ts", "package.json"])
    expect(existsSync(join(t.root, kept)), kept).toBe(true);
  expect(readdirSync(join(t.state, "tmp"))).toEqual(["coverage"]);
  // Row 030-07: the owner's hosts still run; each keeps Vitest's coverage directory there.
  expect(readdirSync(join(t.state, "tmp/coverage"))).toEqual(["coverage-1"]);
}

describe("the dirty mark in owner.json (row 030-02, D4.1 and D4.2)", () => {
  it("keeps the hold and its mark, and is written only while held", async () => {
    const t = host();
    const a = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    expect(await markDirty(t.root, a.hold)).toBe(true);
    expect(a.hold.mark).toMatch(MARK_HEX);
    expect(t.owner()).toEqual({ worktreeId: A, mark: a.hold.mark, dirty: true });
    expect(holds(t.root, a.hold)).toBe(true);

    await handOver(t.root, { worktreeId: B }, new Set(), () => false);
    const taken = t.owner();
    expect(await markDirty(t.root, a.hold)).toBe(false);
    expect(await sweepDirty(t.root, a.hold, new Set())).toBeNull();
    expect(t.owner()).toEqual(taken);
  });

  it("stays dirty when the sweep's last step fails, so the next attach sweeps again", async () => {
    const t = host();
    const a = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    await markDirty(t.root, a.hold);
    const failing = async () => {
      throw new Error("killed while saving");
    };
    await expect(sweepDirty(t.root, a.hold, new Set(), failing)).rejects.toThrow("killed");
    expect(t.owner()).toMatchObject({ dirty: true });
    const again = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    expect(again).toMatchObject({ switched: false, cleaned: true, hold: a.hold });
    expect(t.owner()).toEqual({ worktreeId: A, mark: a.hold.mark });
  });
});

describe("a squeal exec's end on the tree (row 030-02, D4.3 and D4.4)", () => {
  it("removes what the command left, keeps the install, and clears dirty", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, FILES);
    expect(await tree.install()).toMatchObject({ ran: true });
    const { mark } = t.owner();
    await tree.markDirty();
    expect(tree.held()).toBe(true);
    leaveLeftovers(t);

    // The generated test; coverage/ and test-results/, each a file and its directory.
    expect((await tree.sweepDirty()).deleted).toBe(5);
    expectSwept(t);
    expect(t.owner()).toEqual({ worktreeId: A, mark });
    expect(tree.held()).toBe(true);
    expect(existsSync(join(t.state, "installed.json"))).toBe(true);
    expect(await tree.install()).toEqual({ ran: false, command: null });
    expect(t.installs()).toBe(1);
  });

  it("sends again a tracked file the command changed or removed", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, FILES);
    await tree.markDirty();
    writeFileSync(join(t.root, "src/a.ts"), "changed by the command\n");
    rmSync(join(t.root, "test/a.test.ts"));
    await tree.sweepDirty();
    expect(Object.keys(JSON.parse(readFileSync(join(t.state, "files.json"), "utf8")))).toEqual([
      "package.json",
      "package-lock.json",
    ]);
    expect(await attach(tree, FILES)).toEqual(["src/a.ts", "test/a.test.ts"]);
    expect(readFileSync(join(t.root, "src/a.ts"), "utf8")).toBe("a\n");
  });

  it("preserves a sibling host's synced files across repeated dirty sweeps (review 0.1.775 B1)", async () => {
    const t = host();
    const hostA = t.make();
    const hostB = t.make();
    const withB = { ...FILES, "src/b.ts": "b\n" };
    await attach(hostA, FILES);
    expect(await hostA.install()).toMatchObject({ ran: true });
    await attach(hostB, withB);

    await hostA.markDirty();
    await hostA.sweepDirty();
    expect(existsSync(join(t.root, "src/b.ts"))).toBe(true);
    expect(
      Object.keys(JSON.parse(readFileSync(join(t.state, "files.json"), "utf8"))).sort(),
    ).toEqual(Object.keys(withB).sort());

    await hostA.markDirty();
    await hostA.sweepDirty();
    expect(existsSync(join(t.root, "src/b.ts"))).toBe(true);
    expect(
      Object.keys(JSON.parse(readFileSync(join(t.state, "files.json"), "utf8"))).sort(),
    ).toEqual(Object.keys(withB).sort());
    expect(existsSync(join(t.state, "installed.json"))).toBe(true);
    expect(await hostA.install()).toEqual({ ran: false, command: null });
    expect(t.installs()).toBe(1);
  });

  it("drops a sibling file modified or deleted during exec so the next attach resends it", async () => {
    const t = host();
    const hostA = t.make();
    const hostB = t.make();
    const withB = { ...FILES, "src/b.ts": "b\n", "src/c.ts": "c\n" };
    await attach(hostA, FILES);
    await attach(hostB, withB);

    await hostA.markDirty();
    writeFileSync(join(t.root, "src/b.ts"), "mutated by exec\n");
    rmSync(join(t.root, "src/c.ts"));
    await hostA.sweepDirty();

    const recordKeys = Object.keys(JSON.parse(readFileSync(join(t.state, "files.json"), "utf8")));
    expect(recordKeys).not.toContain("src/b.ts");
    expect(recordKeys).not.toContain("src/c.ts");
    expect(await attach(hostB, withB)).toEqual(["src/b.ts", "src/c.ts"]);
    expect(readFileSync(join(t.root, "src/b.ts"), "utf8")).toBe("b\n");
    expect(readFileSync(join(t.root, "src/c.ts"), "utf8")).toBe("c\n");
  });

  it("reconciles a pre-existing sibling host after another host recovers a dirty crash", async () => {
    const t = host();
    const hostA = t.make();
    const hostB = t.make();
    await attach(hostA, FILES);
    await attach(hostB, FILES);

    await hostA.markDirty();
    writeFileSync(join(t.root, "src/a.ts"), "corrupted by crashed exec\n");

    const recovery = t.make();
    const entries = Object.entries(FILES).map(([path, text]) => entry(path, text));
    // Recovery sweeps and drops `src/a.ts` from `files.json`, without writing it yet.
    expect((await recovery.tree(entries, { worktreeId: A })).missing).toEqual(["src/a.ts"]);
    // Pre-existing sibling hostB must read the reconciled record and also report `src/a.ts` missing.
    expect((await hostB.tree(entries, { worktreeId: A })).missing).toEqual(["src/a.ts"]);
  });

  it("refuses once another worktree took the tree, and needs an owner's attach", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, FILES);
    await attach(t.make(), FILES, B);
    await expect(tree.markDirty()).rejects.toBeInstanceOf(HostEnds);
    await expect(tree.sweepDirty()).rejects.toBeInstanceOf(HostEnds);
    expect(t.owner()).not.toHaveProperty("dirty");

    const ownerless = t.make();
    await ownerless.tree([]);
    await expect(ownerless.markDirty()).rejects.toThrow("needs a tree attached with its owner");
  });
});

describe("a squeal exec killed before its end (row 030-02, D4.3 and D4.4)", () => {
  it("is swept at the same worktree's next attach, which keeps the install and the hold", async () => {
    const t = host();
    const tree = t.make();
    await attach(tree, FILES);
    await tree.install();
    await tree.markDirty();
    const { mark } = t.owner();
    leaveLeftovers(t);
    writeFileSync(join(t.root, "src/a.ts"), "changed by the command\n");
    rmSync(join(t.root, "test/a.test.ts"));

    // The CLI and its ssh child die (SIGKILL): no sweep; the host that attaches next is a new process.
    const next = t.make();
    expect(await attach(next, FILES)).toEqual(["src/a.ts", "test/a.test.ts"]);
    expectSwept(t);
    expect(readFileSync(join(t.root, "src/a.ts"), "utf8")).toBe("a\n");
    expect(t.owner()).toEqual({ worktreeId: A, mark });
    expect(tree.held()).toBe(true);
    expect(existsSync(join(t.state, "installed.json"))).toBe(true);
    expect(await next.install()).toEqual({ ran: false, command: null });
    expect(t.installs()).toBe(1);
  });

  it("empties tmp/coverage only at a hand-over to another worktree, whose hosts are gone (row 030-07)", async () => {
    const t = host();
    await attach(t.make(), FILES);
    leaveLeftovers(t);
    await attach(t.make(), FILES, B);
    expect(readdirSync(join(t.state, "tmp"))).toEqual(["coverage"]);
    expect(readdirSync(join(t.state, "tmp/coverage"))).toEqual([]);
  });

  it("is not swept at an attach without the dirty mark", async () => {
    const t = host();
    await attach(t.make(), FILES);
    leaveLeftovers(t);
    expect(await attach(t.make(), FILES)).toEqual([]);
    expect(existsSync(join(t.root, "test/generated.test.ts"))).toBe(true);
  });
});

describe("the host's PATH for a squeal exec (row 030-02, D3.4)", () => {
  it("answers the environment's PATH as installs set it, and empty without one", () => {
    const t = host();
    const tree = t.make();
    expect(tree.envPath()).toBe(t.env.PATH);
    t.env.PATH = `/remote/node/bin:${t.env.PATH}`;
    expect(tree.envPath()).toMatch(/^\/remote\/node\/bin:/);
    expect(createTreeHost(t.root, () => {}, {}).envPath()).toBe("");
  });
});
