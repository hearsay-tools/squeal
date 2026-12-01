import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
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
  packFiles,
  type TreeEntry,
  treeBlob,
} from "../../../src/core/runner-host/remote/tree-wire.js";

/*
 * Spec 026 row 026-96 (remote-tree-owner.md): once another worktree attaches a
 * tree, the previous host's `write` (M1), `install` and `setup` (M2) reject
 * with `HostEnds` before writing anything or taking a lock; a second host of
 * the same worktree beside the first leaves both holding (D8.1).
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tree-host-hold-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "aaaa0000aaaa0000";
const B = "bbbb1111bbbb1111";

const entry = (path: string, text: string): TreeEntry => ({
  path,
  blob: treeBlob(Buffer.from(text)),
});

let n = 0;
function makeHost() {
  const dir = join(scratch, `m${++n}`);
  const root = join(dir, "squeal", "trees", "repo-0123456789abcdef", "root");
  const state = dirname(root);
  mkdirSync(root, { recursive: true });
  const bin = join(dir, "bin");
  mkdirSync(bin, { recursive: true });
  const npmRan = join(dir, "npm-ran");
  writeFileSync(
    join(bin, "npm"),
    `#!/bin/sh\necho ran >> ${JSON.stringify(npmRan)}\nmkdir -p node_modules\n`,
  );
  chmodSync(join(bin, "npm"), 0o755);
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}` };
  const make = () => createTreeHost(root, () => {}, env);
  return { dir, root, state, npmRan, make };
}

async function attach(
  host: ReturnType<typeof createTreeHost>,
  files: Record<string, string>,
  worktreeId?: string,
) {
  const entries = Object.entries(files).map(([path, text]) => entry(path, text));
  const { missing } = await host.tree(
    entries,
    worktreeId === undefined ? undefined : { worktreeId },
  );
  const sent = missing.map((path) => ({
    entry: entry(path, files[path] as string),
    bytes: Buffer.from(files[path] as string),
  }));
  if (sent.length > 0) await host.write({ ...(await packFiles(sent)), removed: [] });
}

describe("TreeHost hold checks M1 and M2 (row 026-96)", () => {
  it("refuses write, install and setup with HostEnds after another worktree attaches, leaving disk and files.json untouched", async () => {
    const t = makeHost();
    const setupRan = join(t.dir, "setup-ran");
    const setupScript = `#!/bin/sh\necho ran >> ${JSON.stringify(setupRan)}\n`;
    const aFiles = {
      "package.json": "{}",
      "package-lock.json": "{}",
      "src/a.ts": "from A\n",
      ".squeal/setup.sh": setupScript,
    };
    const bFiles = {
      "package.json": "{}",
      "package-lock.json": "{}",
      "src/a.ts": "from B\n",
      ".squeal/setup.sh": setupScript,
    };

    const a = t.make();
    expect(a.held()).toBe(true);
    await attach(a, aFiles, A);
    expect(a.held()).toBe(true);

    const b = t.make();
    await attach(b, bFiles, B);
    expect(b.held()).toBe(true);
    expect(a.held()).toBe(false);

    const filesJsonBefore = readFileSync(join(t.state, "files.json"));
    const aFileBefore = readFileSync(join(t.root, "src/a.ts"), "utf8");

    // M1: refused write touches neither existing files, new files, removals, nor files.json.
    const packed = await packFiles([
      { entry: entry("src/a.ts", "overwritten by A\n"), bytes: Buffer.from("overwritten by A\n") },
      { entry: entry("src/only-a.ts", "new from A\n"), bytes: Buffer.from("new from A\n") },
    ]);
    await expect(a.write({ ...packed, removed: ["package.json"] })).rejects.toThrow(HostEnds);
    await expect(a.write({ ...packed, removed: [] })).rejects.toThrow(
      `runner host: its tree was handed to another worktree since it attached (owner.json names ${B})`,
    );
    expect(readFileSync(join(t.root, "src/a.ts"), "utf8")).toBe(aFileBefore);
    expect(existsSync(join(t.root, "src/only-a.ts"))).toBe(false);
    expect(existsSync(join(t.root, "package.json"))).toBe(true);
    expect(readFileSync(join(t.state, "files.json")).equals(filesJsonBefore)).toBe(true);

    // M2: refused install and setup reject with HostEnds without running or taking install.lock.
    await expect(a.install()).rejects.toThrow(HostEnds);
    expect(existsSync(t.npmRan)).toBe(false);
    expect(existsSync(join(t.state, "install.lock"))).toBe(false);

    await expect(a.setup(".squeal/setup.sh")).rejects.toThrow(HostEnds);
    expect(existsSync(setupRan)).toBe(false);
  });

  it("names a hand-over in progress when owner.json holds a taking record", async () => {
    const t = makeHost();
    const a = t.make();
    await attach(a, { "src/a.ts": "a\n" }, A);
    writeFileSync(
      join(t.state, "owner.json"),
      `${JSON.stringify({ worktreeId: "", taking: B, mark: "0123456789abcdef" })}\n`,
    );
    expect(a.held()).toBe(false);
    const packed = await packFiles([
      { entry: entry("src/a.ts", "a2\n"), bytes: Buffer.from("a2\n") },
    ]);
    await expect(a.write({ ...packed, removed: [] })).rejects.toThrow(
      "runner host: its tree was handed to another worktree since it attached (owner.json names a hand-over in progress)",
    );
  });

  it("leaves both hosts holding when a second host of the same worktree attaches beside the first (D8.1)", async () => {
    const t = makeHost();
    const a1 = t.make();
    const a2 = t.make();
    await attach(a1, { "src/a.ts": "v1\n" }, A);
    await attach(a2, { "src/a.ts": "v1\n" }, A);

    expect(a1.held()).toBe(true);
    expect(a2.held()).toBe(true);
    const packed = await packFiles([
      { entry: entry("src/a.ts", "v2\n"), bytes: Buffer.from("v2\n") },
    ]);
    await expect(a1.write({ ...packed, removed: [] })).resolves.toBeUndefined();
    expect(readFileSync(join(t.root, "src/a.ts"), "utf8")).toBe("v2\n");
  });

  it("keeps held() true when tree() was called without an owner", async () => {
    const t = makeHost();
    const unowned = t.make();
    await attach(unowned, { "src/a.ts": "v1\n" });
    await attach(t.make(), { "src/a.ts": "v2\n" }, B);
    expect(unowned.held()).toBe(true);
  });
});
