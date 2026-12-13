import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { REPO_ROOT } from "../../src/harness/build.js";
import { git, initRepo, tempDir } from "../hash/git-repo.js";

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
afterEach(() => cleanup());

// A small stand-in for build:plugin. The real build is exercised on a scratch candidate.
function candidate() {
  const { path: root, cleanup: remove } = tempDir("squeal-prepare-");
  cleanup = remove;
  initRepo(root, {
    "package.json": JSON.stringify({
      name: "squeal",
      version: "0.1.8",
      scripts: { "build:plugin": "node src/build.cjs" },
    }),
    "pnpm-lock.yaml": "lockfileVersion: '9.0'\nimporters:\n  .: {}\n",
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
  const base = git(root, ["rev-parse", "HEAD"]).trim();
  const run = (check = false, target = "0.1.9") =>
    execFileSync(process.execPath, [SCRIPT, ...(check ? ["--check"] : []), base, target], {
      cwd: root,
      encoding: "utf8",
      stdio: "pipe",
    });
  const read = (file: string) => readFileSync(join(root, file), "utf8");
  const commit = () => git(root, ["commit", "-qam", "candidate"]);
  return { root, run, read, commit };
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
