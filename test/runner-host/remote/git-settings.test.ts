import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  appendFileSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, expect, it } from "vitest";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";

/*
 * 032-1263: the machine says which Git settings stand in its tree, in the word that a
 * test's recorder has for them (`configNow`). The key of a test that reads them has it.
 */
const scratch = mkdtempSync(join(tmpdir(), "squeal-git-settings-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

function tree(name: string) {
  const root = join(scratch, name, "root");
  mkdirSync(root, { recursive: true });
  const env = { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1" };
  const git = (...args: string[]) => execFileSync("git", ["-C", root, ...args], { env });
  const says = async () => {
    const host = createTreeHost(root, () => {});
    return (await host.coreEnvironment([])).gitSettings;
  };
  return { root, git, says };
}

it("says the settings of its own tree, and the same for two trees that git made alike", async () => {
  const [one, two] = [tree("one"), tree("another-name")];
  expect(await one.says()).toBeUndefined();
  for (const { git } of [one, two]) git("init", "-q");
  const plain = await one.says();
  const config = join(one.root, ".git/config");
  expect(plain).toBe(createHash("sha1").update(readFileSync(config)).digest("hex"));
  expect(await two.says()).toBe(plain);
  // As the setup of husky does.
  one.git("config", "core.hooksPath", ".husky/_");
  expect(await one.says()).not.toBe(plain);
  expect(await two.says()).toBe(plain);
  two.git("checkout", "-q", "-b", "other");
  expect(await two.says()).toBe(plain);
  rmSync(config);
  expect(await one.says()).toBe("none");
});

it("does not say settings that are more than one file", async () => {
  const { root, git, says } = tree("more");
  git("init", "-q");
  writeFileSync(join(root, ".git/config.worktree"), "");
  expect(await says()).toBe("other");
  appendFileSync(join(root, ".git/config"), "[user]\n");
  expect(await says()).toBe("other");
});
