import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  linkSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { afterEach, expect, it, vi } from "vitest";
import { packageCodexRuntime, RUNTIME_TREE } from "../../scripts/package-codex-runtime.js";
import { prepareRelease } from "../../scripts/prepare-release.js";
import {
  RUNTIME_ARTIFACT_ASSET,
  RUNTIME_DESCRIPTOR_ASSET,
} from "../../src/harness/codex/runtime-release/descriptor.js";
import { git, initRepo, tempDir } from "../hash/git-repo.js";
import { runtimeTree } from "./codex/adapter/fixture.js";

const version = "0.1.900";
const installer = `#!/bin/sh\nSQUEAL_VERSION=${version}\n`;
const cleanups: (() => void)[] = [];
afterEach(() => {
  vi.unstubAllEnvs();
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function save(cwd: string): string {
  git(cwd, ["add", "-A"]);
  git(cwd, ["commit", "-qm", "release"]);
  return git(cwd, ["rev-parse", "HEAD"]).trim();
}

function fixture(release = version) {
  const scratch = tempDir("squeal-prepare-");
  cleanups.push(scratch.cleanup);
  const cwd = join(scratch.path, "repo");
  initRepo(cwd, {
    "package.json": JSON.stringify({ version: release }),
    "install.sh": installer.replace(version, release),
  });
  runtimeTree(join(cwd, RUNTIME_TREE), release);
  return { cwd, out: join(scratch.path, "assets"), commit: save(cwd) };
}

it("does not package a replacement commit or runtime blob under the original SHA", () => {
  // Exercise the guard even when the coordinator has disabled replacements.
  vi.stubEnv("GIT_NO_REPLACE_OBJECTS", undefined);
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

const names = ["install.sh", RUNTIME_ARTIFACT_ASSET, RUNTIME_DESCRIPTOR_ASSET];
const digest = (file: string) => createHash("sha256").update(readFileSync(file)).digest("hex");

it("prints the exact commit, tag and three asset digests on preparation and verification", () => {
  const { cwd, out, commit } = fixture();
  writeFileSync(join(cwd, "install.sh"), "not committed");
  mkdirSync(out);
  const cli = (args: string[]) =>
    execFileSync(
      join(import.meta.dirname, "../../node_modules/.bin/tsx"),
      [
        join(import.meta.dirname, "../../scripts/prepare-release.ts"),
        ...args,
        "--commit",
        commit,
        "--out",
        out,
      ],
      { cwd, encoding: "utf8" },
    );
  const prepared = cli([]);
  expect(readdirSync(out).sort()).toEqual([...names].sort());
  expect(readFileSync(join(out, "install.sh"), "utf8")).toBe(installer);
  for (const result of [prepared, cli(["--verify"])]) {
    expect(result).toContain(`squeal--v${version}`);
    expect(result).toContain(commit);
    for (const name of names) expect(result).toContain(`${digest(join(out, name))}  ${name}`);
  }
});

it("requires a full SHA and will not verify against another commit of the same version and tree", () => {
  const options = fixture();
  for (const commit of ["HEAD", options.commit.slice(0, 12), "f".repeat(40)]) {
    expect(() => prepareRelease({ ...options, commit })).toThrow(/commit/);
  }
  expect(existsSync(options.out)).toBe(false);
  prepareRelease(options);
  git(options.cwd, ["commit", "--allow-empty", "-qm", "different commit"]);
  const commit = git(options.cwd, ["rev-parse", "HEAD"]).trim();
  expect(() => prepareRelease({ ...options, commit, verify: true })).toThrow(
    /squeal-codex-runtime\.json/,
  );
});

it.each([
  "# no pin",
  "SQUEAL_VERSION=0.1.899",
  `${installer}export SQUEAL_VERSION=0.1.899`,
  `${installer}${installer}`,
])("rejects missing, stale or ambiguous installer pin %s even with a replacement", (text) => {
  const options = fixture();
  writeFileSync(join(options.cwd, "install.sh"), text);
  const commit = save(options.cwd);
  git(options.cwd, ["replace", commit, options.commit]);
  expect(() => prepareRelease({ ...options, commit })).toThrow(/install.sh.*SQUEAL_VERSION/);
  expect(existsSync(options.out)).toBe(false);
});

it.each(["install.sh", "package.json"])("requires a committed regular file at %s", (name) => {
  const options = fixture();
  const path = join(options.cwd, name);
  renameSync(path, `${path}.saved`);
  symlinkSync(
    name === "install.sh" ? `SQUEAL_VERSION=${version}` : JSON.stringify({ version }),
    path,
  );
  const commit = save(options.cwd);
  expect(() => prepareRelease({ ...options, commit })).toThrow(/regular file/);
  expect(existsSync(options.out)).toBe(false);
});

it("refuses an output symlink, including in an ancestor and on verify", () => {
  const options = fixture();
  const alias = `${options.out}.link`;
  mkdirSync(options.out);
  symlinkSync(options.out, alias);
  for (const out of [alias, join(alias, "assets")]) {
    expect(() => prepareRelease({ ...options, out })).toThrow(/directory/);
  }
  expect(readdirSync(options.out)).toEqual([]);
  prepareRelease(options);
  expect(() => prepareRelease({ ...options, out: alias, verify: true })).toThrow(/directory/);
});

it("does not overwrite or certify partial output or extra entries", () => {
  const options = fixture();
  const { out } = options;
  mkdirSync(out);
  writeFileSync(join(out, "install.sh"), "partial");
  for (const verify of [true, false])
    expect(() => prepareRelease({ ...options, verify })).toThrow(/assets|empty/);
  expect(readdirSync(out)).toEqual(["install.sh"]);
  expect(readFileSync(join(out, "install.sh"), "utf8")).toBe("partial");
  const fresh = { ...options, out: `${out}.fresh` };
  prepareRelease(fresh);
  expect(() => prepareRelease(fresh)).toThrow(/empty/);
  writeFileSync(join(fresh.out, "extra"), "");
  expect(() => prepareRelease({ ...fresh, verify: true })).toThrow(/assets/);
});

it("does not follow a dangling asset link or verify linked copies with identical bytes", () => {
  const options = fixture();
  const { out } = options;
  mkdirSync(out);
  symlinkSync(`${out}.missing`, join(out, "install.sh"));
  expect(() => prepareRelease(options)).toThrow(/empty/);
  expect(existsSync(`${out}.missing`)).toBe(false);
  for (const link of [linkSync, symlinkSync]) {
    const fresh = { ...options, out: `${out}.${link.name}` };
    prepareRelease(fresh);
    const path = join(fresh.out, RUNTIME_DESCRIPTOR_ASSET);
    const other = `${fresh.out}.copy`;
    renameSync(path, other);
    link(other, path);
    expect(() => prepareRelease({ ...fresh, verify: true })).toThrow(/regular file/);
  }
});

it.each(names)("rejects changed %s without modifying it", (name) => {
  const options = fixture();
  prepareRelease(options);
  const path = join(options.out, name);
  const changed = readFileSync(path);
  changed[0] = 0;
  writeFileSync(path, changed);
  expect(() => prepareRelease({ ...options, verify: true })).toThrow(name);
  expect(readFileSync(path)).toEqual(changed);
});

it("rejects a valid substitute runtime with a consistent digest and a forged commit claim", () => {
  const options = fixture();
  const { cwd, out, commit } = options;
  runtimeTree(join(cwd, RUNTIME_TREE), version, "// different runtime");
  const substitute = save(cwd);
  prepareRelease({ ...options, commit: substitute });
  const descriptor = join(out, RUNTIME_DESCRIPTOR_ASSET);
  writeFileSync(descriptor, readFileSync(descriptor, "utf8").replace(substitute, commit));
  git(cwd, ["replace", commit, substitute]);
  expect(() => prepareRelease({ ...options, verify: true })).toThrow(RUNTIME_ARTIFACT_ASSET);
});

it("rejects a non-string root version rather than coercing it to the runtime version", () => {
  const options = fixture();
  writeFileSync(join(options.cwd, "package.json"), JSON.stringify({ version: [version] }));
  const commit = save(options.cwd);
  expect(() => prepareRelease({ ...options, commit })).toThrow(/package.json.*version/);
  expect(existsSync(options.out)).toBe(false);
});

it("does not truncate a runtime path at a tab and silently overwrite the original entry", () => {
  const options = fixture();
  const path = join(options.cwd, RUNTIME_TREE, "dist", "runtime.mjs");
  writeFileSync(`${path}\talias`, readFileSync(path));
  const commit = save(options.cwd);
  expect(() => prepareRelease({ ...options, commit })).toThrow(/unsafe runtime path/);
  expect(existsSync(options.out)).toBe(false);
});

it("refuses an invalid UTF-8 name in the committed runtime", () => {
  const options = fixture();
  const prefix = join(options.cwd, RUNTIME_TREE, "bad-");
  writeFileSync(Buffer.concat([Buffer.from(prefix), Buffer.from([0xff])]), "bad name");
  const commit = save(options.cwd);
  expect(() => prepareRelease({ ...options, commit })).toThrow(/utf-?8/i);
  expect(existsSync(options.out)).toBe(false);
});

it("will not prepare a stable Rust release with only the old three assets", () => {
  const options = fixture("0.2.0");
  expect(() => prepareRelease(options)).toThrow(/--bundles/);
  expect(existsSync(options.out)).toBe(false);
});

it("pins all four packages to this commit on both preparation and verification", async () => {
  const { packageRustBundle } = await import("../../scripts/package-rust-bundle.js");
  const options = fixture("0.2.0");
  const { cwd, commit, out } = options;
  const binary = join(cwd, "binary");
  writeFileSync(binary, "fixture");
  const bundles = join(cwd, "bundles");
  const release = { ...options, bundles };
  for (const target of [
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
  ]) {
    expect(() => prepareRelease(release)).toThrow(/missing regular release asset/);
    await packageRustBundle({ binary, target, commit, version: "0.2.0", out: bundles });
  }
  const lines = prepareRelease(release);
  expect(readdirSync(out)).toHaveLength(11);
  expect(prepareRelease({ ...release, verify: true })).toBe(lines);
  const { publishRelease } = await import("../../scripts/publish-release.js");
  const commands: string[][] = [];
  const uploaded = readdirSync(out).map((name) => ({
    name,
    digest: `sha256:${digest(join(out, name))}`,
    state: "uploaded",
  }));
  let complete = false;
  const run = (args: string[]) => {
    commands.push(args);
    if (args[0] === "api")
      return args[1]?.includes("commits/")
        ? commit
        : JSON.stringify(complete ? uploaded : uploaded.slice(1));
    if (args[1] === "view")
      return JSON.stringify({ isDraft: true, databaseId: 123, tagName: "squeal--v0.2.0" });
    return "";
  };
  const publish = () => publishRelease({ ...release, notes: "review" }, run);
  expect(publish).toThrow(/incomplete/);
  expect(commands.some((args) => args[1] === "edit")).toBe(false);
  complete = true;
  publish();
  expect(commands.find((args) => args[1] === "create")).toEqual(
    expect.arrayContaining(uploaded.map((asset) => join(out, asset.name))),
  );
  expect(commands.at(-1)).toContain("--draft=false");
  writeFileSync(join(out, "squeal-darwin-arm64.tar.gz"), "edited");
  commands.length = 0;
  expect(publish).toThrow(/differs/);
  expect(commands).toEqual([]);
  expect(() => prepareRelease({ ...release, verify: true })).toThrow(/differs/);
  writeFileSync(join(cwd, "other"), "later");
  expect(() => prepareRelease({ ...release, commit: save(cwd) })).toThrow(/does not match/);
}, 30000);
