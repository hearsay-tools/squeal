import { execFileSync } from "node:child_process";
import { chmodSync, readFileSync, unlinkSync } from "node:fs";
import { join } from "node:path";
import { afterEach, expect, it, vi } from "vitest";
import { REPO_ROOT } from "../../src/harness/build.js";
import { git, initRepo, tempDir, writeFile } from "../hash/git-repo.js";

const SCRIPT = join(REPO_ROOT, "scripts/prepare-version.ts");
const ADAPTER = "plugins/codex/.codex-plugin/plugin.json";
const MANIFESTS = [
  "plugins/claude-code/.claude-plugin/plugin.json",
  "plugins/claude-code/package.json",
  "plugins/codex-runtime/.codex-plugin/plugin.json",
  "plugins/codex-runtime/runtime.json",
  "plugins/pi/package.json",
  "plugins/opencode/package.json",
  "plugins/antigravity/plugin.json",
];
const BUNDLE = "plugins/pi/dist/worker.mjs";
const pin = (version: string) => `SQUEAL_VERSION=${version}\n`;
const manifest = (version: string) => JSON.stringify({ version });
let cleanup: () => void;
afterEach(() => {
  vi.unstubAllEnvs();
  cleanup();
});

// A small stand-in for build:plugin. The real build is exercised on a scratch candidate.
function candidate() {
  const { path: root, cleanup: remove } = tempDir("squeal-prepare-");
  cleanup = remove;
  initRepo(root, {
    "package.json": manifest("0.1.8"),
    "bin/pnpm": `#!/bin/sh
      case "$*" in
        "install --frozen-lockfile --offline --ignore-scripts") exit 0 ;;
        "run build:plugin") exec node src/build.cjs ;;
        *) exit 2 ;;
      esac`,
    "src/build.cjs": `const fs = require('node:fs');
      const { version } = require('../package.json');
      for (const file of ${JSON.stringify(MANIFESTS)}) fs.writeFileSync(file, JSON.stringify({version}));
      fs.mkdirSync('plugins/pi/dist', {recursive:true});
      fs.writeFileSync('${BUNDLE}', 'built ' + version);`,
    "install.sh": pin("0.1.8"),
    ...Object.fromEntries(MANIFESTS.map((file) => [file, manifest("0.1.8")])),
    [BUNDLE]: "built 0.1.8",
    [ADAPTER]: manifest("1.0.0"),
    "plugins/codex/seed/runtime.json": manifest("0.0.1"),
  });
  chmodSync(join(root, "bin/pnpm"), 0o755);
  git(root, ["commit", "-qam", "executable pnpm stub"]);
  const base = git(root, ["rev-parse", "HEAD"]).trim();
  const run = (check = false, target = "0.1.9") =>
    execFileSync(process.execPath, [SCRIPT, ...(check ? ["--check"] : []), base, target], {
      cwd: root,
      env: { ...process.env, PATH: `${join(root, "bin")}:${process.env.PATH}` },
      encoding: "utf8",
      stdio: "pipe",
    });
  const read = (file: string) => readFileSync(join(root, file), "utf8");
  const commit = () => git(root, ["commit", "-qam", "candidate"]);
  return { root, base, run, read, commit };
}

it("prepares one exact patch twice, never stages, and verifies the committed candidate", () => {
  const { root, run, read, commit } = candidate();
  run();
  expect(read("install.sh")).toBe(pin("0.1.9"));
  expect(read(BUNDLE)).toBe("built 0.1.9");
  for (const path of MANIFESTS) expect(JSON.parse(read(path)).version).toBe("0.1.9");
  expect(read(ADAPTER)).toBe(manifest("1.0.0"));
  expect(read("plugins/codex/seed/runtime.json")).toBe(manifest("0.0.1"));
  const diff = git(root, ["diff"]);
  run();
  expect(git(root, ["diff"])).toBe(diff);
  expect(git(root, ["diff", "--cached"])).toBe("");
  commit();
  run(true);
  expect(git(root, ["status", "--porcelain"])).toBe("");
});

it.each(["0.1.7", "0.1.8", "0.1.10", "0.2.0", "0.1.09", "0.1.9-rc"])(
  "refuses target %s",
  (target) => {
    const { root, run } = candidate();
    expect(() => run(false, target)).toThrow(/expected next patch 0\.1\.9/);
    expect(git(root, ["status", "--porcelain"])).toBe("");
  },
);

it("does not downgrade a newer HEAD even if an old base suggests the target", () => {
  const { root, run, commit } = candidate();
  writeFile(root, "package.json", manifest("0.1.10"));
  commit();
  expect(() => run()).toThrow(/HEAD is 0\.1\.10/);
});

it.each([
  ["install.sh", pin("0.1.8")],
  ["install.sh", pin("0.1.9") + pin("0.1.8")],
  ["install.sh", ""],
  ["plugins/pi/package.json", undefined],
  ["plugins/claude-code/package.json", "{"],
  ["plugins/antigravity/plugin.json", "{}"],
  ["plugins/codex-runtime/runtime.json", manifest("0.1.8")],
  [BUNDLE, "stale source with version 0.1.9"],
  [BUNDLE, undefined],
] as const)("rejects committed drift without repairing %s (%s)", (path, content) => {
  const { root, run, commit } = candidate();
  run();
  if (content === undefined) unlinkSync(join(root, path));
  else writeFile(root, path, content);
  commit();
  expect(() => run(true)).toThrow(path);
  expect(git(root, ["status", "--porcelain"])).toBe("");
});

it("never overwrites staged or unstaged local work", () => {
  const { root, run, read } = candidate();
  writeFile(root, BUNDLE, "local work");
  expect(() => run()).toThrow(/dirty candidate/);
  expect(read(BUNDLE)).toBe("local work");
  git(root, ["add", BUNDLE]);
  expect(() => run()).toThrow(/staged/);
  expect(git(root, ["show", `:${BUNDLE}`])).toBe("local work");
  expect(read("install.sh")).toBe(pin("0.1.8"));
});

it("keeps check:version's independent adapter gate even with a root raise", () => {
  const { root, run, commit } = candidate();
  writeFile(root, "plugins/codex/seed/runtime.json", manifest("0.0.2"));
  commit();
  expect(() => run()).toThrow(/fixed Codex plugin/);
  expect(git(root, ["status", "--porcelain"])).toBe("");
});

it("does not let a Git replacement hide the actual base version", () => {
  vi.stubEnv("GIT_NO_REPLACE_OBJECTS", undefined);
  const { root, run, base, commit } = candidate();
  writeFile(root, "package.json", manifest("0.1.7"));
  commit();
  const older = git(root, ["rev-parse", "HEAD"]).trim();
  git(root, ["switch", "--detach", "-q", base]);
  git(root, ["replace", base, older]);
  expect(() => run(false, "0.1.8")).toThrow(/expected next patch 0\.1\.9/);
});

it("does not mistake an unrelated source edit for an idempotent second preparation", () => {
  const { root, run } = candidate();
  run();
  writeFile(root, "src/build.cjs", "uncommitted source");
  expect(() => run()).toThrow(/dirty candidate/);
});

it("prepares the one 0.1.812 to 0.2.0 cutover, replacing the daemon files with native entries", () => {
  const { root, read } = candidate();
  for (const file of ["package.json", ...MANIFESTS]) writeFile(root, file, manifest("0.1.812"));
  writeFile(root, "install.sh", pin("0.1.812"));
  writeFile(
    root,
    "src/build.cjs",
    read("src/build.cjs").replace(BUNDLE, "plugins/pi/dist/native.mjs"),
  );
  git(root, ["commit", "-qam", "last 0.1"]);
  const base = git(root, ["rev-parse", "HEAD"]).trim();
  const run = (args: string[]) =>
    execFileSync(process.execPath, [SCRIPT, ...args, base, "0.2.0"], {
      cwd: root,
      env: { ...process.env, PATH: `${join(root, "bin")}:${process.env.PATH}` },
      encoding: "utf8",
    });
  run([]);
  run([]);
  expect(read("plugins/pi/dist/native.mjs")).toBe("built 0.2.0");
  expect(() => read(BUNDLE)).toThrow(/ENOENT/);
  git(root, ["add", "plugins/pi/dist/native.mjs"]);
  git(root, ["commit", "-qam", "first 0.2"]);
  expect(run(["--check"])).toContain("verified 0.2.0");
});
