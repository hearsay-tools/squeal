import { chmodSync, mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { toAbsolute } from "../../src/core/fs/paths.js";
import type { AbsolutePath, RelativePath } from "../../src/core/types/common.js";
import {
  type CandidateContext,
  candidatesForReconcile,
  candidatesFromHints,
} from "../../src/core/watcher/candidates.js";
import { Exclusions } from "../../src/core/watcher/exclusions.js";
import { makeRepo, readFileStat } from "./helpers.js";

interface MatrixFixture {
  readonly root: AbsolutePath;
  readonly parent: AbsolutePath;
  readonly extDir: AbsolutePath;
  readonly foreignRepo: AbsolutePath;
  readonly cleanup: () => void;
  readonly ctx: (tracked: readonly RelativePath[]) => CandidateContext;
}

/**
 * Builds a single `makeRepo()` worktree holding every path shape `candidatesForReconcile`
 * and `candidatesFromHints` distinguish, so row 025-34 preserves every answer and ordering.
 */
function buildMatrixFixture(): MatrixFixture {
  const repo = makeRepo();
  const root = repo.root;
  const parent = dirname(root);

  // External target for an observed symlinked directory, with a file and a nested repo inside it.
  const extDir = join(parent, "external-dir");
  mkdirSync(join(extDir, "nested-in-link", ".git"), { recursive: true });
  writeFileSync(join(extDir, "inside.ts"), "export const inside = 1;\n");
  writeFileSync(join(extDir, "nested-in-link", "nope.ts"), "export const nope = 1;\n");

  // External target inside another repository: appears in `links` but not `linkedDirs`.
  const foreignRepo = join(parent, "foreign-repo");
  mkdirSync(join(foreignRepo, ".git"), { recursive: true });
  writeFileSync(join(foreignRepo, "secret.ts"), "export const secret = 1;\n");

  // Symlink to a file and symlinks to directories.
  symlinkSync(join(root, "src", "a.ts"), join(root, "src", "link-to-file.ts"));
  symlinkSync(extDir, join(root, "linked-dir"));
  symlinkSync(foreignRepo, join(root, "foreign-link"));

  // Nested repositories: one with a `.git` directory, one with a `.git` file (worktree/submodule).
  mkdirSync(join(root, "nested-dir", ".git"), { recursive: true });
  writeFileSync(join(root, "nested-dir", "inner.ts"), "export const nestedDir = 1;\n");
  mkdirSync(join(root, "nested-file"), { recursive: true });
  writeFileSync(join(root, "nested-file", ".git"), "gitdir: ../nowhere\n");
  writeFileSync(join(root, "nested-file", "inner.ts"), "export const nestedFile = 1;\n");

  // Extra entries under `src/lib` (a tracked directory) to pin walkFiles filtering in hints.
  writeFileSync(join(root, "src", "lib", "ignored.log"), "ignored\n");
  mkdirSync(join(root, "src", "lib", "subrepo", ".git"), { recursive: true });
  writeFileSync(join(root, "src", "lib", "subrepo", "skip.ts"), "export const skip = 1;\n");

  // Untracked directory (not in trackedPaths) and status-only / ignored files and directories.
  mkdirSync(join(root, "src", "untracked-dir"), { recursive: true });
  writeFileSync(join(root, "src", "untracked-dir", "c.ts"), "export const c = 1;\n");
  writeFileSync(join(root, "src", "status-only.ts"), "export const statusOnly = 1;\n");
  writeFileSync(join(root, "debug.log"), "ignored file\n");
  mkdirSync(join(root, "build"), { recursive: true });
  writeFileSync(join(root, "build", "artifact.js"), "console.log(1);\n");
  mkdirSync(join(root, "node_modules", "pkg"), { recursive: true });
  writeFileSync(join(root, "node_modules", "pkg", "index.js"), "module.exports = {};\n");
  writeFileSync(join(parent, "outside.ts"), "export const outside = 1;\n");

  const extraFiles = new Set<RelativePath>(["out/gen.js"]);
  const exclusions = new Exclusions({
    root,
    excluded: [toAbsolute(root, "out"), toAbsolute(root, "node_modules")],
    extraFiles: [toAbsolute(root, "out/gen.js")],
  });

  return {
    root,
    parent,
    extDir,
    foreignRepo,
    cleanup: repo.cleanup,
    ctx: (tracked) => ({
      root,
      exclusions,
      extraFiles,
      trackedPaths: () => tracked,
    }),
  };
}

describe("pass candidates: pin today's answers (025-33)", () => {
  let cleanup = () => {};
  afterEach(() => {
    cleanup();
    cleanup = () => {};
  });

  it("candidatesForReconcile returns exact paths, stats, links and linkedDirs in order", async () => {
    const fx = buildMatrixFixture();
    cleanup = fx.cleanup;

    const tracked: RelativePath[] = [
      "src/a.ts",
      "src/missing.ts",
      "src/a.ts/child.ts",
      "src/lib",
      "src/link-to-file.ts",
      "linked-dir",
      "foreign-link",
      "nested-dir",
      "nested-dir/inner.ts",
      "nested-dir/sub/absent.ts",
      "nested-file",
      "nested-file/inner.ts",
      ".git",
      ".git/HEAD",
      "src/.git/config",
    ];
    const statusPaths: RelativePath[] = [
      "src/status-only.ts",
      "nested-dir/from-status.ts",
      "nested-file/from-status.ts",
      ".git/index",
    ];

    const result = await candidatesForReconcile(fx.ctx(tracked), statusPaths);

    expect(result.paths).toEqual([
      { path: "foreign-link", stat: readFileStat(join(fx.root, "foreign-link")) },
      { path: "linked-dir", stat: readFileStat(join(fx.root, "linked-dir")) },
      {
        path: "linked-dir/inside.ts",
        stat: readFileStat(join(fx.root, "linked-dir", "inside.ts")),
      },
      { path: "out/gen.js", stat: readFileStat(join(fx.root, "out", "gen.js")) },
      { path: "src/a.ts", stat: readFileStat(join(fx.root, "src", "a.ts")) },
      { path: "src/a.ts/child.ts", stat: null },
      { path: "src/lib", stat: null },
      { path: "src/link-to-file.ts", stat: readFileStat(join(fx.root, "src", "link-to-file.ts")) },
      { path: "src/missing.ts", stat: null },
      { path: "src/status-only.ts", stat: readFileStat(join(fx.root, "src", "status-only.ts")) },
    ]);
    expect(result.links).toEqual(
      new Map([
        ["foreign-link", fx.foreignRepo],
        ["linked-dir", fx.extDir],
      ]),
    );
    expect(result.linkedDirs).toEqual(new Map([["linked-dir", fx.extDir]]));
  });

  it("candidatesFromHints returns exact paths, ignoredDirs and linkedDirs including deleted directory", async () => {
    const fx = buildMatrixFixture();
    cleanup = fx.cleanup;

    const tracked: RelativePath[] = [
      "src/a.ts",
      "src/missing.ts",
      "src/lib",
      "src/lib/b.ts",
      "src/gone-dir/one.ts",
      "src/gone-dir/sub/two.ts",
      "src/gone-dir-sibling/keep.ts",
    ];

    const hints: AbsolutePath[] = [
      join(fx.parent, "outside.ts"),
      toAbsolute(fx.root, ".git"),
      toAbsolute(fx.root, ".git/HEAD"),
      toAbsolute(fx.root, "node_modules/pkg/index.js"),
      toAbsolute(fx.root, "nested-dir"),
      toAbsolute(fx.root, "nested-dir/inner.ts"),
      toAbsolute(fx.root, "nested-file"),
      toAbsolute(fx.root, "nested-file/inner.ts"),
      toAbsolute(fx.root, "src/a.ts"),
      toAbsolute(fx.root, "src/missing.ts"),
      toAbsolute(fx.root, "src/a.ts/child.ts"),
      toAbsolute(fx.root, "src/lib"),
      toAbsolute(fx.root, "src/untracked-dir"),
      toAbsolute(fx.root, "src/link-to-file.ts"),
      toAbsolute(fx.root, "linked-dir"),
      toAbsolute(fx.root, "foreign-link"),
      toAbsolute(fx.root, "out/gen.js"),
      toAbsolute(fx.root, "src/status-only.ts"),
      toAbsolute(fx.root, "debug.log"),
      toAbsolute(fx.root, "build"),
      toAbsolute(fx.root, "src/gone-dir"),
    ];

    const result = await candidatesFromHints(fx.ctx(tracked), hints);

    // Note: unlike candidatesForReconcile (which probes parentDir for symlinks),
    // candidatesFromHints calls nested.isInside(rel) before lstat, so `foreign-link/.git`
    // resolves through the symlink and drops `foreign-link` before `paths` or `linkedDirs`.
    expect(result.paths).toEqual([
      { path: "linked-dir", stat: readFileStat(join(fx.root, "linked-dir")) },
      { path: "out/gen.js", stat: readFileStat(join(fx.root, "out", "gen.js")) },
      { path: "src/a.ts", stat: readFileStat(join(fx.root, "src", "a.ts")) },
      { path: "src/a.ts/child.ts", stat: null },
      { path: "src/gone-dir", stat: null },
      { path: "src/gone-dir/one.ts", stat: null },
      { path: "src/gone-dir/sub/two.ts", stat: null },
      { path: "src/lib", stat: null },
      { path: "src/lib/b.ts", stat: readFileStat(join(fx.root, "src", "lib", "b.ts")) },
      { path: "src/link-to-file.ts", stat: readFileStat(join(fx.root, "src", "link-to-file.ts")) },
      { path: "src/missing.ts", stat: null },
      { path: "src/status-only.ts", stat: readFileStat(join(fx.root, "src", "status-only.ts")) },
      {
        path: "src/untracked-dir/c.ts",
        stat: readFileStat(join(fx.root, "src", "untracked-dir", "c.ts")),
      },
    ]);
    expect(result.ignoredDirs).toEqual(["build"]);
    expect(result.linkedDirs).toEqual(["linked-dir"]);
  });

  it("propagates non-missing lstat errors in both candidatesForReconcile and candidatesFromHints", async () => {
    const repo = makeRepo();
    const locked = join(repo.root, "locked");
    mkdirSync(locked);
    writeFileSync(join(locked, "inside.ts"), "export const x = 1;\n");
    chmodSync(locked, 0o000);
    cleanup = () => {
      chmodSync(locked, 0o755);
      repo.cleanup();
    };

    // Guard: root ignores directory permissions; this host runs unprivileged.
    expect(process.getuid?.()).not.toBe(0);

    const ctx: CandidateContext = {
      root: repo.root,
      exclusions: new Exclusions({ root: repo.root, excluded: [], extraFiles: [] }),
      extraFiles: new Set(),
      trackedPaths: () => ["locked/inside.ts"],
    };

    await expect(candidatesForReconcile(ctx, [])).rejects.toMatchObject({ code: "EACCES" });
    await expect(
      candidatesFromHints(ctx, [toAbsolute(repo.root, "locked/inside.ts")]),
    ).rejects.toMatchObject({ code: "EACCES" });
  });
});
