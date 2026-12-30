import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { expect, it, vi } from "vitest";
import { buildPlugin } from "../../src/harness/build.js";
import { CLAUDE_CODE_PLUGIN } from "../../src/harness/claude-code/build.js";
import { buildCodexRuntime, CODEX_RUNTIME } from "../../src/harness/codex/build.js";
import { tempDir } from "../store/helpers.js";

const version = "0.2.0";
async function fixture() {
  const home = tempDir("rust-default-");
  const claude = join(home, ".claude/plugins/cache/hearsay/squeal", version);
  const codex = join(home, ".codex/plugins/data/squeal-hearsay/versions", version);
  for (const path of [claude, codex]) mkdirSync(join(path, "dist/cli"), { recursive: true });
  writeFileSync(join(claude, "dist/cli/front-desk.mjs"), "stale engine");
  await buildPlugin({ ...CLAUDE_CODE_PLUGIN, pluginDir: claude }, version);
  await buildCodexRuntime({ ...CODEX_RUNTIME, pluginDir: codex }, version);
  const env = {
    HOME: home,
    PATH: `${dirname(process.execPath)}:/usr/bin:/bin`,
    TMPDIR: home,
    XDG_RUNTIME_DIR: home,
    SQUEAL_RELEASE_SOURCE: join(home, "offline"),
  };
  const run = (args: string[]) =>
    spawnSync(process.execPath, args, {
      env,
      cwd: home,
      encoding: "utf8",
      input: "{}",
      timeout: 3000,
    });
  return { home, claude, codex, run, env };
}

it("ships the old launch paths but no store, daemon or worker in stable 0.2", async () => {
  const { claude, codex, run } = await fixture();
  for (const dir of [claude, codex]) {
    expect(readdirSync(join(dir, "dist/cli")).sort()).toEqual(["ps.mjs", "squeal.mjs"]);
    for (const name of ["ps", "squeal"]) {
      const path = join(dir, `dist/cli/${name}.mjs`);
      expect(statSync(path).mode & 0o777).toBe(0o755);
      expect(readFileSync(path, "utf8").length).toBeLessThan(500);
      const result = run([path, "--version"]);
      expect(result.status).toBe(1);
      expect(result.stderr).toMatch(/Squeal.*install/);
    }
  }
});

it("tells both first sessions that validation is paused, without waiting for a download", async () => {
  const { claude, codex, run } = await fixture();
  for (const args of [
    [join(claude, "dist/session-start.mjs")],
    [
      "--input-type=module",
      "-e",
      `import {runRuntimeHook} from ${JSON.stringify(join(codex, "dist/runtime.mjs"))};await runRuntimeHook('session-start','{}',process.env)`,
    ],
  ]) {
    const start = Date.now();
    const result = run(args);
    expect(Date.now() - start).toBeLessThan(1800);
    expect(result.status, result.stderr).toBe(0);
    expect(JSON.parse(result.stdout).hookSpecificOutput.additionalContext).toMatch(
      /not watching.*retry/i,
    );
  }
});

it("a refreshed plugin installs once, outside the hook, then both harnesses use that same binary offline", async () => {
  const { home, claude, codex, run, env } = await fixture();
  const { packageRustBundle } = await import("../../scripts/package-rust-bundle.js");
  const binary = join(home, "program");
  const log = join(home, "events");
  writeFileSync(
    binary,
    `#!/bin/sh
if [ "$1" = --version ]; then echo ${version}; exit; fi
if [ "$3" = session-start ]; then
  [ "$SQUEAL_BACKGROUND_REGISTRATION" = 1 ] || exit 1
  if echo delivered; then exit 1; fi
fi
printf '%s\\n' "$*" >> "$HOME/events"
cat >> "$HOME/events"
`,
    { mode: 0o755 },
  );
  // Even the installer's process inventory is private to this fixture.
  writeFileSync(join(home, "ps"), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
  env.PATH = `${home}:${env.PATH}`;
  const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
  const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
  await packageRustBundle({
    binary,
    version,
    target,
    out: env.SQUEAL_RELEASE_SOURCE,
    commit: "a".repeat(40),
  });
  // The public action uses its tag's exact package, never a user's
  // installation or plugin. It must not create one even on a fresh runner.
  const checkout = join(home, "action");
  cpSync("ci", join(checkout, "ci"), { recursive: true });
  cpSync(claude, join(checkout, "plugins/claude-code"), { recursive: true });
  cpSync("package.json", join(checkout, "package.json"));
  const actionEnv = { ...env, GITHUB_ENV: join(home, "github.env"), RUNNER_TEMP: home };
  const setup = spawnSync("sh", [join(checkout, "ci/setup.sh")], {
    env: actionEnv,
    encoding: "utf8",
  });
  expect(setup.stdout, setup.stderr).toContain(`Squeal ${version} on Node`);
  expect(existsSync(join(home, ".local"))).toBe(false);
  const exports = Object.fromEntries(
    readFileSync(actionEnv.GITHUB_ENV, "utf8")
      .trim()
      .split("\n")
      .map((line) => line.split("=")),
  );
  expect(existsSync(exports.SQUEAL_NODE_TEST_REPORTER)).toBe(true);
  expect(
    spawnSync(join(checkout, "ci/bin/squeal"), ["--version"], {
      env: { ...actionEnv, ...exports },
      encoding: "utf8",
    }).stdout.trim(),
  ).toBe(version);
  expect(existsSync(join(home, ".local"))).toBe(false);
  mkdirSync(join(claude, "bin"), { recursive: true });
  writeFileSync(
    join(claude, "bin/squeal-launcher"),
    readFileSync("plugins/claude-code/bin/squeal-launcher"),
    { mode: 0o755 },
  );
  const start = run([join(claude, "dist/session-start.mjs")]);
  expect(start.status, start.stderr).toBe(0);
  await vi.waitFor(
    () => expect(readFileSync(log, "utf8")).toContain("hook claude-code session-start\n{}"),
    { timeout: 5000 },
  );
  env.SQUEAL_RELEASE_SOURCE = join(home, "gone");
  expect(
    spawnSync(join(home, ".local/bin/squeal"), ["--version"], {
      env,
      encoding: "utf8",
    }).stdout.trim(),
  ).toBe(version);
  for (const dir of [claude, codex])
    expect(run([join(dir, "dist/cli/squeal.mjs"), "--version"]).stdout.trim()).toBe(version);
  const codexHook = run([
    "--input-type=module",
    "-e",
    `import {runRuntimeHook} from ${JSON.stringify(join(codex, "dist/runtime.mjs"))};await runRuntimeHook('user-prompt-submit','{}',process.env)`,
  ]);
  expect(codexHook.status, codexHook.stderr).toBe(0);
  expect(readFileSync(log, "utf8")).toContain("hook codex user-prompt-submit\n{}");
}, 10000);

it("the Pi, OpenCode and Antigravity packages don't retain a Node engine", async () => {
  const { buildDist } = await import("../../src/harness/build.js");
  const { PI_PLUGIN } = await import("../../src/harness/pi/build.js");
  const { ANTIGRAVITY_PLUGIN } = await import("../../src/harness/antigravity/build.js");
  const { buildOpencodeDist } = await import("../../src/harness/opencode/build.js");
  const home = tempDir("native-shim-");
  const make = async (name: string) => {
    const out = join(home, name, "dist");
    const meta =
      name === "opencode"
        ? await buildOpencodeDist(out, version)
        : await buildDist(name === "pi" ? PI_PLUGIN : ANTIGRAVITY_PLUGIN, out, version);
    expect(
      Object.keys(meta.inputs).filter((path) => /src\/(store|daemon|runners)\//.test(path)),
    ).toEqual([]);
    expect(readdirSync(join(out, "cli")).sort()).toEqual(["ps.mjs", "squeal.mjs"]);
    return out;
  };
  expect(readFileSync(join(await make("pi"), "extension.mjs"), "utf8")).toContain("export default");
  expect(readFileSync(join(await make("opencode"), "plugin.mjs"), "utf8")).toContain(
    "export default",
  );
  expect(readFileSync(join(await make("antigravity"), "session-start.mjs"), "utf8")).toContain(
    'hook("antigravity"',
  );
});

it("a refresh respects an explicit rollback even offline", async () => {
  const { home, claude, codex, run } = await fixture();
  const native = join(home, ".local/share/squeal/native");
  const old = join(native, "rollback/0.1.812");
  for (const dir of ["claude-code", "codex"]) {
    const dist = join(old, dir, "dist");
    mkdirSync(join(dist, "cli"), { recursive: true });
    writeFileSync(join(dist, "cli/squeal.mjs"), 'console.log("0.1.812")');
    writeFileSync(join(dist, "session-start.mjs"), 'console.log("returned Claude")');
    writeFileSync(
      join(dist, "runtime.mjs"),
      'export function runRuntimeHook() { console.log("returned Codex") }',
    );
  }
  writeFileSync(join(native, "rollback-pin"), "0.1.812");
  expect(run([join(claude, "dist/cli/squeal.mjs"), "--version"]).stdout).toBe("0.1.812\n");
  expect(run([join(claude, "dist/session-start.mjs")]).stdout).toBe("returned Claude\n");
  expect(
    run([
      "--input-type=module",
      "-e",
      `import {runRuntimeHook} from ${JSON.stringify(join(codex, "dist/runtime.mjs"))};await runRuntimeHook('session-start','{}',process.env)`,
    ]).stdout,
  ).toBe("returned Codex\n");
});

it("keeps an installed 0.1.812 on unsupported hosts, even after a cache refresh", async () => {
  const { home, claude, codex, env, run } = await fixture();
  const override = join(home, "unsupported.cjs");
  writeFileSync(override, 'Object.defineProperty(process,"arch",{value:"ia32"});');
  Object.assign(env, { NODE_OPTIONS: `--require=${override}` });
  const result = spawnSync("sh", [join(claude, "dist/install.sh")], { env, encoding: "utf8" });
  expect(result.status).not.toBe(0);
  expect(result.stderr).toMatch(/no package.*ia32.*0.1.812/);
  expect(existsSync(join(home, ".local"))).toBe(false);
  const cli = join(claude, "dist/cli/squeal.mjs");
  expect(run([cli, "--version"]).status).toBe(1);
  for (const root of [claude, codex]) {
    const old = join(dirname(root), "0.1.812");
    const manifest = join(old, root === claude ? ".claude-plugin/plugin.json" : "runtime.json");
    mkdirSync(dirname(manifest), { recursive: true });
    writeFileSync(manifest, JSON.stringify({ version: "0.1.812" }));
    mkdirSync(join(old, "dist/cli"), { recursive: true });
    writeFileSync(join(old, "dist/cli/squeal.mjs"), 'console.log("0.1.812")');
    writeFileSync(join(old, "dist/session-start.mjs"), 'console.log("old Claude")');
    writeFileSync(
      join(old, "dist/runtime.mjs"),
      'export function runRuntimeHook() { console.log("old Codex") }',
    );
  }
  expect(run([cli, "--version"]).stdout).toBe("0.1.812\n");
  expect(run([cli, "update"]).status).toBe(1);
  expect(run([join(claude, "dist/session-start.mjs")]).stdout).toBe("old Claude\n");
  expect(
    run([
      "--input-type=module",
      "-e",
      `import {runRuntimeHook} from ${JSON.stringify(join(codex, "dist/runtime.mjs"))};await runRuntimeHook('session-start','{}',process.env)`,
    ]).stdout,
  ).toBe("old Codex\n");
  expect(existsSync(join(home, ".local"))).toBe(false);
});
