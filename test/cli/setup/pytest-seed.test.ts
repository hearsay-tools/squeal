import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { seedPytest } from "../../../src/cli/pytest-seed.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/* Row 005-152: a seeded pytest entry lists each `exclude` glob once. */

const roots: string[] = [];
afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function worktree(files: Readonly<Record<string, string>>) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "pytest-seed-dedup-"))) as AbsolutePath;
  roots.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return { root, tracked: Object.keys(files) };
}

describe("seedPytest exclude", () => {
  it.each([
    ["setup.cfg", "[tool:pytest]\nnorecursedirs = .git __pypackages__ node_modules\n"],
    [
      "pyproject.toml",
      '[project]\nname = "app"\n\n[tool.pytest.ini_options]\nnorecursedirs = [".git", "__pypackages__", "node_modules"]\n',
    ],
  ])("lists __pypackages__ once when %s names it in norecursedirs", (file, text) => {
    const { root, tracked } = worktree({ [file]: text, "tests/test_a.py": "" });
    const [entry] = seedPytest(root, tracked, {}).projects;
    expect(entry?.exclude).toEqual(["**/__pypackages__/**", "**/.git/**", "**/node_modules/**"]);
  });
});
