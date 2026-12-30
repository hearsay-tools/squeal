import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it, onTestFinished } from "vitest";
import { lastRelease } from "./trees.js";

it("compares with the last stable tag even when a beta is closer", () => {
  const root = mkdtempSync(join(tmpdir(), "squeal-tags-"));
  onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args: string[]) => execFileSync("git", args, { cwd: root });
  git("init", "-q");
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.org");
  const release = (version: string) => {
    git("commit", "--no-gpg-sign", "--allow-empty", "-qm", version);
    git("tag", "--no-sign", `squeal--v${version}`);
  };
  release("0.1.812");
  release("0.2.0-beta.256");
  expect(lastRelease(root)).toBe("squeal--v0.1.812");
  release("0.2.0");
  release("0.2.1-rc.1");
  expect(lastRelease(root)).toBe("squeal--v0.2.0");
});
