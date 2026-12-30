import { execFileSync } from "node:child_process";
import {
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  unlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative } from "node:path";
import { versionBumpProblem } from "./check-version-bump.ts";

// From a clean candidate with dependencies installed (the scratch build uses the offline store):
//   node scripts/prepare-version.ts origin/main 0.1.123
// Review and commit the diff yourself. Before pushing the exact candidate:
//   node scripts/prepare-version.ts --check origin/main 0.1.123
// Both modes run the check:version rule and build:plugin. Neither writes the index.
const manifests = [
  "plugins/claude-code/.claude-plugin/plugin.json",
  "plugins/claude-code/package.json",
  "plugins/codex-runtime/.codex-plugin/plugin.json",
  "plugins/codex-runtime/runtime.json",
  "plugins/pi/package.json",
  "plugins/opencode/package.json",
  "plugins/antigravity/plugin.json",
];

const git = (...args: string[]) => execFileSync("git", args, { encoding: "utf8" }).trimEnd();
const read = (root: string, path: string) => readFileSync(join(root, path), "utf8");

function version(text: string, path: string): string {
  let value: unknown;
  try {
    value = JSON.parse(text)?.version;
  } catch (cause) {
    throw new Error(`${path}: malformed JSON`, { cause });
  }
  if (typeof value !== "string" || !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(value)) {
    throw new Error(`${path}: expected a major.minor.patch version`);
  }
  return value;
}

// The shared build skips absent manifests, and rewrites others even if they were malformed.
// Require the entire set before and after generation, including the pin outside the build.
function verify(root: string, expected: string): void {
  for (const path of ["package.json", ...manifests]) {
    if (version(read(root, path), path) !== expected)
      throw new Error(`${path}: expected ${expected}`);
  }
  const pins = read(root, "install.sh").match(/^[ \t]*(?:export[ \t]+)?SQUEAL_VERSION\b.*$/gm);
  if (pins?.length !== 1 || pins[0] !== `SQUEAL_VERSION=${expected}`) {
    throw new Error(`install.sh: expected exactly one SQUEAL_VERSION=${expected}`);
  }
}

function build(root: string, target: string): void {
  const pkg = JSON.parse(read(root, "package.json"));
  pkg.version = target;
  writeFileSync(join(root, "package.json"), `${JSON.stringify(pkg, null, 2)}\n`);
  writeFileSync(
    join(root, "install.sh"),
    read(root, "install.sh").replace(/^SQUEAL_VERSION=.*$/m, `SQUEAL_VERSION=${target}`),
  );
  // esbuild bakes relative paths to node_modules into the bundles. A symlink back to the
  // caller's install would produce different bytes even from the exact same sources.
  execFileSync("pnpm", ["install", "--frozen-lockfile", "--offline", "--ignore-scripts"], {
    cwd: root,
  });
  execFileSync("pnpm", ["run", "build:plugin"], { cwd: root, stdio: "inherit" });
  verify(root, target);
}

function prepare(root: string, baseRef: string, target: string, check: boolean): void {
  const base = git("rev-parse", "--verify", "--end-of-options", `${baseRef}^{commit}`);
  const head = git("rev-parse", "HEAD");
  git("merge-base", "--is-ancestor", base, head);
  const before = version(git("show", `${base}:package.json`), "base package.json");
  const next = before.replace(/\d+$/, (patch) => String(BigInt(patch) + 1n));
  const cutover = before === "0.1.812" && target === "0.2.0";
  if (!cutover && target !== next) throw new Error(`expected next patch ${next} over ${before}`);
  const current = version(git("show", `${head}:package.json`), "HEAD package.json");
  if (current !== target && (check || current !== before)) {
    throw new Error(
      `package.json: HEAD is ${current}, expected ${check ? target : `${before} or ${target}`}`,
    );
  }
  const problem = versionBumpProblem(base, head, process.cwd(), check ? undefined : target);
  if (problem) throw new Error(problem);
  if (git("diff", "--cached", "--name-only", head)) throw new Error("commit staged changes first");

  const originals = exportCandidate(root);
  verify(root, current);
  build(root, target);
  const changes = generatedChanges(root, originals, cutover);
  const dirty = git("status", "--porcelain", "--untracked-files=all", "-z");
  if (git("rev-parse", "HEAD") !== head) throw new Error("HEAD moved during preparation");
  if (check && changes.size) throw new Error(`build drift: ${[...changes.keys()].join(", ")}`);
  writeChanges(changes, originals, dirty, check);
  console.log(
    `${check ? "verified" : "prepared"} ${target} over ${base} (${changes.size} files written)`,
  );
}

function writeChanges(
  changes: Map<string, Buffer | null>,
  originals: Map<string, Buffer>,
  dirty: string,
  check: boolean,
) {
  if (dirty) {
    const paths = new Set(dirty.split("\0").filter(Boolean));
    const same =
      paths.size === changes.size &&
      [...changes].every(([path, bytes]) =>
        bytes === null
          ? paths.has(` D ${path}`)
          : paths.has(`${originals.has(path) ? " M" : "??"} ${path}`) &&
            readFileSync(path).equals(bytes),
      );
    if (check || !same)
      throw new Error(`dirty candidate, not overwriting:\n${[...paths].join("\n")}`);
    changes.clear(); // A second preparation before commit has nothing left to do.
  }
  for (const [path, bytes] of changes) {
    if (bytes === null) unlinkSync(path);
    else {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, bytes, { flag: originals.has(path) ? "w" : "wx" });
    }
  }
}

// Export the clean index, never untracked sources or the independently released fixed adapter.
function exportCandidate(root: string): Map<string, Buffer> {
  const files = git(
    "ls-files",
    "-z",
    "--",
    "src",
    "plugins",
    ":!plugins/codex",
    "package.json",
    "install.sh",
    "LICENSE",
    "THIRD_PARTY_NOTICES",
    "tsconfig.json",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "test/fixtures/lint/toolchain/package.json",
  )
    .split("\0")
    .filter(Boolean);
  execFileSync("git", ["checkout-index", `--prefix=${root}/`, "--stdin", "-z"], {
    input: `${files.join("\0")}\0`,
  });
  const originals = new Map<string, Buffer>();
  for (const path of files) {
    const file = join(root, path);
    if (!lstatSync(file).isFile()) throw new Error(`not a regular input: ${path}`);
    if (path === "package.json" || path === "install.sh" || path.startsWith("plugins/")) {
      originals.set(path, readFileSync(file));
    }
  }
  // Start without dist so a removed entry cannot survive a rebuild.
  for (const plugin of readdirSync(join(root, "plugins"))) {
    rmSync(join(root, "plugins", plugin, "dist"), { recursive: true, force: true });
  }
  return originals;
}

function matchesIfPresent(path: string, expected: Buffer) {
  const info = lstatSync(path, { throwIfNoEntry: false });
  return !info || (info.isFile() && readFileSync(path).equals(expected));
}

function generatedChanges(root: string, originals: Map<string, Buffer>, cutover: boolean) {
  const changes = new Map<string, Buffer | null>();
  const reshapable = (path: string) =>
    cutover && /^plugins\/(claude-code|codex-runtime|pi|opencode|antigravity)\/dist\//.test(path);
  for (const entry of readdirSync(join(root, "plugins"), {
    recursive: true,
    withFileTypes: true,
  })) {
    if (entry.isDirectory()) continue;
    const path = relative(root, join(entry.parentPath, entry.name));
    if (entry.isFile() && !originals.has(path) && reshapable(path)) {
      if (!matchesIfPresent(path, readFileSync(join(root, path))))
        throw new Error(`unexpected local file: ${path}`);
      changes.set(path, readFileSync(join(root, path)));
      continue;
    }
    if (!entry.isFile() || !originals.has(path))
      throw new Error(`unexpected build output: ${path}`);
  }
  for (const [path, original] of originals) {
    if (reshapable(path) && !lstatSync(join(root, path), { throwIfNoEntry: false })) {
      if (!matchesIfPresent(path, original)) throw new Error(`dirty candidate: ${path}`);
      changes.set(path, null);
      continue;
    }
    const generated = readFileSync(join(root, path));
    if (!lstatSync(path).isFile()) throw new Error(`not a regular file: ${path}`);
    const actual = readFileSync(path);
    if (!actual.equals(original) && !actual.equals(generated))
      throw new Error(`dirty candidate: ${path}`);
    if (!original.equals(generated)) changes.set(path, generated);
  }
  return changes;
}

process.env.GIT_NO_REPLACE_OBJECTS = "1";
process.env.GIT_OPTIONAL_LOCKS = "0";
const args = process.argv.slice(2);
const check = args[0] === "--check";
if (check) args.shift();
const [base, target] = args;
if (!base || !target || args.length !== 2)
  throw new Error("usage: node scripts/prepare-version.ts [--check] <base> <next-patch>");
const root = mkdtempSync(join(tmpdir(), "squeal-prepare-"));
try {
  prepare(root, base, target, check);
} finally {
  rmSync(root, { force: true, recursive: true });
}
