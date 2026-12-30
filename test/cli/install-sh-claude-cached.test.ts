// 032-428: a Claude session keeps the hook commands it read at start. After
// install.sh switches to native, those cached `<plugin>/hooks/run node ...
// /dist/<event>.mjs` commands must reach the native hook, never start a TS
// daemon, and both rollbacks must restore the shipped runner exactly.
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { expect, it, onTestFinished } from "vitest";

const native = process.env.SQUEAL_BIN ?? resolve("rust/target/debug/squeal");
const script = resolve("install.sh");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const digest = (bytes: string | Buffer) => createHash("sha256").update(bytes).digest("hex");
const contents = (path: string) => readFileSync(path, "utf8");
const mode = (path: string) => statSync(path).mode & 0o777;

// The shipped bodies of plugins/claude-code/hooks/run, rebuilt from the
// current one: 0.1.633 to 0.1.812 (ffec4231a2), 0.1.630 (9a8504f0a4), 0.1.230 (3bd95a6e60).
const current = contents("plugins/claude-code/hooks/run");
const guard = current.slice(0, current.indexOf("\nfi\n") + 4);
const guarded = current.replace(/# SessionStart in a stable.*?\nfi\n/s, "");
const v812 = guarded.replace(/# A marketplace refresh.*?\ndone\n/s, "");
const v630 = v812
  .replace(
    "# The command is node or a path ending in /node; the carry keeps that path.\ncase $1 in node | */node)",
    'if [ "$1" = node ]; then',
  )
  .replace("    node_cmd=$1\n", "")
  .replace('set -- "$node_cmd" --import', "set -- node --import")
  .replace("  ;;\nesac\nexec", "fi\nexec");
const v230 = `${guard}exec "$@"\n`;
const shipped = { "0.1.230": v230, "0.1.630": v630, "0.1.812": v812, guarded, guard: current };

function nativeRunner(home: string) {
  const launch = contents(join(home, "bin/squeal")).split("\n").slice(2).join("\n");
  return `${guard}# Native hook
[ "$#" -gt 0 ] || exit 0
for arg do :; done
case "$arg" in
  *.mjs) event=\${arg##*/}; set -- hook claude-code "\${event%.mjs}" ;;
  *) exit 0 ;;
esac
${launch}`;
}

function fixture() {
  const home = realpathSync(mkdtempSync(join(tmpdir(), "sq-428-")));
  onTestFinished(() => rmSync(home, { recursive: true, force: true }));
  const tools = join(home, "tools");
  const env = {
    HOME: home,
    XDG_DATA_HOME: join(home, "data"),
    XDG_STATE_HOME: join(home, "state"),
    XDG_CONFIG_HOME: join(home, "config"),
    XDG_CACHE_HOME: join(home, "cache"),
    XDG_RUNTIME_DIR: join(home, "run"),
    TMPDIR: join(home, "tmp"),
    SQUEAL_BIN_DIR: join(home, "bin"),
    SQUEAL_NATIVE_HOME: join(home, "native 'beta"),
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR, env.SQUEAL_BIN_DIR])
    mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  copyFileSync("plugins/claude-code/bin/squeal-launcher", join(env.SQUEAL_BIN_DIR, "squeal"));
  const assets = join(home, "assets");
  const binary = join(home, "squeal");
  const pack = (release: string) => {
    rmSync(assets, { recursive: true, force: true });
    writeFileSync(
      binary,
      `#!/bin/sh\nif [ "$1" = --version ]; then echo ${release}; else echo "$@"; fi\n`,
      { mode: 0o755 },
    );
    execFileSync(
      process.execPath,
      [
        "--import",
        "tsx",
        "scripts/package-rust-bundle.ts",
        "--binary",
        binary,
        "--target",
        target,
        "--version",
        release,
        "--out",
        assets,
      ],
      { env },
    );
  };
  const withAssets = { ...env, SQUEAL_RELEASE_SOURCE: assets };
  const run = (...args: string[]) =>
    execFileSync("sh", [script, ...args], { env: withAssets, cwd: home, stdio: "pipe" });
  const rust = (...args: string[]) =>
    execFileSync(native, ["update", ...args], { env: withAssets, cwd: home, stdio: "pipe" });
  const plugins = join(home, ".claude/plugins");
  const roots = new Map<string, string>();
  const plugin = (dir: string, body: string, fileMode: number) => {
    const root = join(plugins, dir);
    mkdirSync(join(root, "hooks"), { recursive: true });
    copyFileSync("plugins/claude-code/hooks/hooks.json", join(root, "hooks/hooks.json"));
    writeFileSync(join(root, "hooks/run"), body);
    chmodSync(join(root, "hooks/run"), fileMode);
    roots.set(root, body);
    return root;
  };
  for (const [v, body] of Object.entries(shipped))
    plugin(`cache/hearsay/squeal/${v}`, body, v === "0.1.630" ? 0o775 : 0o755);
  // A registry installPath outside the cache is switched too.
  const registered = plugin("local/squeal", current, 0o755);
  writeFileSync(
    join(plugins, "installed_plugins.json"),
    JSON.stringify({ version: 2, plugins: { "squeal@hearsay": [{ installPath: registered }] } }),
  );
  return { home, env, pack, run, rust, roots };
}

// Replays a command exactly as the session cached it, with a hook payload on
// stdin that must never be read as a script.
function cached(env: NodeJS.ProcessEnv, cwd: string, ...args: string[]) {
  const [command, ...rest] = args;
  const out = spawnSync(command as string, rest, {
    env: { ...env, CLAUDE_PROJECT_DIR: cwd },
    cwd,
    input: `touch ${join(cwd, "stdin-ran")}\n`,
    encoding: "utf8",
  });
  expect(existsSync(join(cwd, "stdin-ran"))).toBe(false);
  return { status: out.status, stdout: out.stdout };
}

function expectOriginals(roots: Map<string, string>) {
  for (const [root, body] of roots) {
    expect(contents(join(root, "hooks/run"))).toBe(body);
    expect(mode(join(root, "hooks/run"))).toBe(root.endsWith("0.1.630") ? 0o775 : 0o755);
    expect(contents(join(root, "hooks/hooks.json"))).toBe(
      contents("plugins/claude-code/hooks/hooks.json"),
    );
  }
}

it("pins the shipped runners, which share one guard", () => {
  const pinned = contents(script).match(/const claudeRunners = new Set\(\[([^\]]+)\]\)/)?.[1];
  const hashes = [...(pinned ?? "").matchAll(/'([0-9a-f]{64})'/g)].map((m) => m[1]);
  expect(hashes).toEqual(Object.values(shipped).map(digest));
  for (const body of Object.values(shipped)) expect(body.startsWith(guard)).toBe(true);
  expect(guard).toMatch(/\[ "\$#" -gt 0 \] \|\| exit 0\nif \[ "\$1" = --if-squeal \]; then\n/);
});

it("routes every cached runner command to the native hook and rolls back byte for byte", {
  timeout: 30000,
}, () => {
  const { home, env, pack, run, roots } = fixture();
  pack("0.2.0-beta.1");
  run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--claude");
  const repo = join(home, "repo");
  const bare = join(home, "bare");
  mkdirSync(repo);
  mkdirSync(bare);
  writeFileSync(join(repo, "squeal.config.json"), "{}");
  for (const root of roots.keys()) {
    const runner = join(root, "hooks/run");
    expect(contents(runner)).toBe(nativeRunner(home));
    expect(mode(runner)).toBe(0o755);
    const node = ["node", "--disable-warning=ExperimentalWarning"];
    for (const event of ["session-start", "user-prompt-submit", "stop", "waiter"])
      expect(cached(env, repo, runner, ...node, join(root, `dist/${event}.mjs`))).toEqual({
        status: 0,
        stdout: `hook claude-code ${event}\n`,
      });
    const tool = [runner, "--if-squeal", ...node, join(root, "dist/pre-tool-use.mjs")];
    expect(cached(env, repo, ...tool).stdout).toBe("hook claude-code pre-tool-use\n");
    expect(cached(env, bare, ...tool)).toEqual({ status: 0, stdout: "" });
    expect(cached(env, repo, runner)).toEqual({ status: 0, stdout: "" });
  }
  // New sessions read the native declarations; the registry-only plugin keeps
  // its hooks.json, whose runner is now native.
  const declared = (root: string) =>
    JSON.parse(contents(join(root, "hooks/hooks.json"))).hooks.SessionStart[0].hooks[0].command;
  const stable = declared("plugins/claude-code");
  for (const root of roots.keys())
    if (root.includes("/cache/")) expect(declared(root)).toContain("hooks/claude-code");
    else expect(declared(root)).toBe(stable);
  // A repeated installation keeps the shipped originals.
  pack("0.2.0-beta.2");
  run("--prerelease", "--version", "0.2.0-beta.2", "--yes", "--claude");
  for (const root of roots.keys())
    expect(contents(join(root, "hooks/run"))).toBe(nativeRunner(home));
  run("--rollback", "--yes");
  expectOriginals(roots);
});

it("refuses an unrecognized or changed runner before switching", { timeout: 30000 }, () => {
  const { env, pack, run, roots } = fixture();
  pack("0.2.0-beta.1");
  const [root] = [...roots.keys()];
  const runner = join(root as string, "hooks/run");
  const install = () => run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--claude");
  for (const custom of [
    current.replace('exec "$@"', 'echo mine\nexec "$@"'),
    `#!/bin/sh\necho mine\n${guard}`,
    `${guard}exec "$@"`,
  ]) {
    writeFileSync(runner, custom);
    expect(install).toThrow(`unrecognized Squeal plugin hooks: ${runner}`);
    expect(contents(runner)).toBe(custom);
    expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
  }
  writeFileSync(runner, roots.get(root as string) as string);
  install();
  const edited = `${contents(runner)}echo mine\n`;
  writeFileSync(runner, edited);
  pack("0.2.0-beta.2");
  expect(() => run("--prerelease", "--version", "0.2.0-beta.2", "--yes", "--claude")).toThrow(
    `modified since installation: ${runner}`,
  );
  expect(() => run("--rollback", "--yes")).toThrow(`modified since installation: ${runner}`);
  expect(contents(runner)).toBe(edited);
});

it.skipIf(!existsSync(native))(
  "keeps the runners consistent across the Rust updater and both cross-rollbacks",
  { timeout: 60000 },
  () => {
    const { home, env, pack, run, rust, roots } = fixture();
    pack("0.2.0-beta.1");
    run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--claude");
    pack("0.2.0-beta.2");
    rust("--prerelease", "--version", "0.2.0-beta.2", "--yes");
    for (const root of roots.keys())
      expect(contents(join(root, "hooks/run"))).toBe(nativeRunner(home));
    rust("--rollback", "--yes");
    expectOriginals(roots);
    expect(existsSync(join(env.SQUEAL_NATIVE_HOME, "current"))).toBe(false);
    rust("--prerelease", "--version", "0.2.0-beta.2", "--yes");
    for (const [root, body] of roots)
      if (body !== v230) expect(contents(join(root, "hooks/run"))).toBe(nativeRunner(home));
    run("--rollback", "--yes");
    expectOriginals(roots);
  },
);

it("skips a cached plugin from before the shipped runner", { timeout: 30000 }, () => {
  const { home, pack, run } = fixture();
  const old = join(home, ".claude/plugins/cache/hearsay/squeal/0.1.229");
  mkdirSync(join(old, "hooks"), { recursive: true });
  copyFileSync("plugins/claude-code/hooks/hooks.json", join(old, "hooks/hooks.json"));
  pack("0.2.0-beta.1");
  run("--prerelease", "--version", "0.2.0-beta.1", "--yes", "--claude");
  expect(existsSync(join(old, "hooks/run"))).toBe(false);
});
