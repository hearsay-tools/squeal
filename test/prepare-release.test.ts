import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { packageCodexRuntime, RUNTIME_TREE } from "../scripts/package-codex-runtime.js";
import { runtimeTree } from "./harness/codex/adapter/fixture.js";
import { git, initRepo, tempDir } from "./hash/git-repo.js";

const version = "0.1.900";
const installer = `#!/bin/sh\nSQUEAL_VERSION=${version}\n`;
const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function save(cwd: string): string {
  git(cwd, ["add", "-A"]);
  git(cwd, ["commit", "-qm", "release"]);
  return git(cwd, ["rev-parse", "HEAD"]).trim();
}

function fixture() {
  const scratch = tempDir("squeal-prepare-");
  cleanups.push(scratch.cleanup);
  const cwd = join(scratch.path, "repo");
  initRepo(cwd, { "package.json": JSON.stringify({ version }), "install.sh": installer });
  runtimeTree(join(cwd, RUNTIME_TREE), version);
  return { cwd, out: join(scratch.path, "assets"), commit: save(cwd) };
}

it("does not package a replacement commit or runtime blob under the original SHA", () => {
  const options = fixture();
  const { cwd, commit } = options;
  const path = `${RUNTIME_TREE}/dist/runtime.mjs`;
  const original = git(cwd, ["rev-parse", `HEAD:${path}`]).trim();
  writeFileSync(join(cwd, path), "// replacement");
  const replacement = save(cwd);
  git(cwd, ["replace", commit, replacement]);
  git(cwd, ["replace", original, git(cwd, ["rev-parse", `HEAD:${path}`]).trim()]);
  expect(git(cwd, ["show", `${commit}:${path}`])).toBe("// replacement");
  expect(packageCodexRuntime(options).commit).toBe(commit);
});
