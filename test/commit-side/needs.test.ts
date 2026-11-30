import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { type NotHeldInput, notHeld } from "../../src/core/commit-side/needs.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import { onCleanUp } from "../scheduler/cleanup.js";

interface Fixture {
  readonly tree: AbsolutePath;
  readonly callerRoot: AbsolutePath;
}

function makeFixture(): Fixture {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "sq-not-held-")));
  onCleanUp(() => rmSync(dir, { recursive: true, force: true }));
  const tree = join(dir, "tree") as AbsolutePath;
  const callerRoot = join(dir, "caller") as AbsolutePath;
  const write = (base: string, rel: string) => {
    mkdirSync(dirname(join(base, rel)), { recursive: true });
    writeFileSync(join(base, rel), "x\n");
  };
  write(tree, "tracked.ts");
  write(tree, "installed.js");
  write(tree, "copied.test.ts");
  write(tree, "both.ts");
  mkdirSync(join(tree, "dir"), { recursive: true });
  write(callerRoot, "gen.ts");
  write(callerRoot, "caller-tracked.ts");
  write(callerRoot, "both.ts");
  return { tree, callerRoot };
}

describe("notHeld (row 023-103)", () => {
  const atCommit = new Set<RelativePath>(["tracked.ts"]);
  const atHead = new Set<RelativePath>(["tracked.ts", "caller-tracked.ts", "both.ts"]);

  const cases: readonly {
    readonly name: string;
    readonly path: RelativePath;
    readonly input: (f: Fixture) => NotHeldInput;
    readonly expected: boolean;
  }[] = [
    {
      name: "atCommit: path held at the commit is not missing",
      path: "tracked.ts",
      input: (f) => ({ atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } }),
      expected: false,
    },
    {
      name: "atCommit: held at commit beats untracked in caller worktree",
      path: "gen.ts",
      input: (f) => ({
        atCommit: new Set<RelativePath>(["gen.ts"]),
        tree: f.tree,
        caller: { root: f.callerRoot, atHead },
      }),
      expected: false,
    },
    {
      name: "tree: untracked file present in tree is not held",
      path: "installed.js",
      input: (f) => ({ atCommit, tree: f.tree }),
      expected: true,
    },
    {
      name: "tree: untracked file in tree counts even when tracked at caller HEAD",
      path: "both.ts",
      input: (f) => ({ atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } }),
      expected: true,
    },
    {
      name: "tree: path absent from tree and caller is not missing",
      path: "absent.ts",
      input: (f) => ({ atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } }),
      expected: false,
    },
    {
      name: "copied: path written on purpose into tree is held",
      path: "copied.test.ts",
      input: (f) => ({
        atCommit,
        tree: f.tree,
        copied: new Set<RelativePath>(["copied.test.ts"]),
      }),
      expected: false,
    },
    {
      name: "copied: omitted means path in tree is not held",
      path: "copied.test.ts",
      input: (f) => ({ atCommit, tree: f.tree }),
      expected: true,
    },
    {
      name: "listed: daemon holds a folder whose listing matches the commit",
      path: "dir/",
      input: (f) => ({ atCommit, tree: f.tree, listed: (p) => p === "dir/" }),
      expected: false,
    },
    {
      name: "listed: daemon refuses a folder whose listing does not match",
      path: "dir/",
      input: (f) => ({ atCommit, tree: f.tree, listed: () => false }),
      expected: true,
    },
    {
      name: "listed: omitted (calls) never holds a folder",
      path: "dir/",
      input: (f) => ({ atCommit, tree: f.tree }),
      expected: true,
    },
    {
      name: "caller: generated input untracked at caller HEAD counts when absent from tree",
      path: "gen.ts",
      input: (f) => ({ atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } }),
      expected: true,
    },
    {
      name: "caller: omitted ignores files present only in caller worktree",
      path: "gen.ts",
      input: (f) => ({ atCommit, tree: f.tree }),
      expected: false,
    },
    {
      name: "caller.atHead: path tracked at caller HEAD and absent from tree is not generated",
      path: "caller-tracked.ts",
      input: (f) => ({ atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } }),
      expected: false,
    },
  ];

  it.each(cases)("$name", ({ path, input, expected }) => {
    const f = makeFixture();
    expect(notHeld(input(f))(path)).toBe(expected);
  });

  it("calls (needsOf) and daemon (commit-start) differ only by listed and copied", () => {
    const f = makeFixture();
    const shared = { atCommit, tree: f.tree, caller: { root: f.callerRoot, atHead } };
    const callSide = notHeld({ ...shared, copied: new Set<RelativePath>(["copied.test.ts"]) });
    const daemonSide = notHeld({ ...shared, listed: (p) => p === "dir/" });

    const allPaths: readonly RelativePath[] = [
      "tracked.ts",
      "installed.js",
      "both.ts",
      "gen.ts",
      "caller-tracked.ts",
      "absent.ts",
      "copied.test.ts",
      "dir/",
    ];

    const diffs = allPaths
      .filter((p) => callSide(p) !== daemonSide(p))
      .map((p) => ({ path: p, call: callSide(p), daemon: daemonSide(p) }));

    expect(diffs).toEqual([
      { path: "copied.test.ts", call: false, daemon: true },
      { path: "dir/", call: true, daemon: false },
    ]);

    // Without copied or listed, both callers agree on every path.
    const plain = notHeld(shared);
    expect(allPaths.map((p) => plain(p))).toEqual([
      false,
      true,
      true,
      true,
      false,
      false,
      true,
      true,
    ]);
  });
});
