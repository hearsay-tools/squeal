import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { PackageImport } from "../../src/core/types/runner.js";
import { git } from "../hash/git-repo.js";
import { writeInstall } from "../keys/install.js";
import { type CatchUpFile, type CatchUpRepo, catchUpRepo } from "./catch-up-fixture.js";

/*
 * Row 025-59: a generic per-file packages fixture. An npm install with a
 * package graph, and a test file `T` whose closure lists `SRC`, whose
 * `import "<name>"` lines a walk reads as package imports.
 */

export const T = "test/a.test.ts";
export const SRC = "src/a.ts";
export const FILES: CatchUpFile[] = [{ path: T, ms: 1, imports: [SRC] }];

/** The package imports the walk reads from `root`'s `SRC` now. */
export function packagesIn(root: string): PackageImport[] {
  const text = readFileSync(join(root, SRC), "utf8");
  return [...text.matchAll(/^import "([^"]+)";$/gm)].map((m) => ({
    from: "src",
    name: m[1] ?? "",
  }));
}

export function install(root: string, ext: string, other = "1.0.0"): void {
  writeInstall(root, {
    "node_modules/ext": { version: ext },
    "node_modules/ext2": { version: "1.0.0" },
    "node_modules/other": { version: other },
  });
}

export function setImports(root: string, ...names: string[]): void {
  writeFileSync(join(root, SRC), names.map((n) => `import "${n}";\n`).join(""));
}

/** `repo` with `SRC` importing `ext`, installed in both worktrees and ignored, committed. */
export function packagesRepo(): CatchUpRepo {
  const repo = catchUpRepo(FILES);
  writeFileSync(join(repo.main, ".gitignore"), "node_modules/\n");
  git(repo.main, ["add", ".gitignore"]);
  for (const root of [repo.main, repo.other]) {
    install(root, "1.0.0");
    setImports(root, "ext");
  }
  git(repo.main, ["commit", "-qam", "imports ext"]);
  git(repo.other, ["reset", "-q", "--hard", "main"]);
  return repo;
}
