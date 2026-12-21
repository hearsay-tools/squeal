// 032-446 (ADR 0006 decision 6): a stable hook, waiter or command that is
// already running keeps its old code after the files switch. install.sh must
// refuse while one runs, before the stop and again after sealing the hooks,
// restore everything on a late refusal, and switch once they have ended.
import { execFileSync, type SpawnOptions, spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { expect, it, onTestFinished } from "vitest";

const script = resolve("install.sh");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const VERSION = "0.2.0-beta.7";
// A loaded stable entry: it marks itself loaded, then holds until released.
const HELD = `import { existsSync, writeFileSync } from "node:fs";
const { LOADED, GO } = process.env;
if (LOADED) writeFileSync(LOADED, String(process.pid));
for (const until = Date.now() + 60000; GO && !existsSync(GO) && Date.now() < until; )
  await new Promise((r) => setTimeout(r, 20));
`;
// The first ps after the hooks are sealed is the final check's. Let a writer
// arrive exactly then, after the early check and the stop have passed.
const PS = `#!/bin/sh
if [ -n "\${ARRIVE-}" ] && [ ! -e "$ARRIVE" ] && grep -q '# Native hook' "$SEALED" 2>/dev/null; then
  : > "$ARRIVE"; i=0
  until [ -e "$ARRIVED" ] || [ $i -ge 500 ]; do sleep 0.02; i=$((i+1)); done
fi
PATH=/usr/bin:/bin exec ps "$@"
`;

function fixture() {
  const home = realpathSync(mkdtempSync("/tmp/sq-446-"));
  onTestFinished(() => rmSync(home, { recursive: true, force: true }));
  const tools = join(home, "tools");
  const env: NodeJS.ProcessEnv = {
    HOME: home,
    XDG_DATA_HOME: join(home, "data"),
    XDG_STATE_HOME: join(home, "state"),
    XDG_CONFIG_HOME: join(home, "config"),
    XDG_CACHE_HOME: join(home, "cache"),
    XDG_RUNTIME_DIR: join(home, "run"),
    TMPDIR: join(home, "tmp"),
    SQUEAL_BIN_DIR: join(home, "bin"),
    SQUEAL_NATIVE_HOME: join(home, "native"),
    SQUEAL_RELEASE_SOURCE: join(home, "assets"),
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR, env.SQUEAL_BIN_DIR] as string[])
    mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  writeFileSync(join(tools, "ps"), PS, { mode: 0o755 });
  copyFileSync("plugins/claude-code/bin/squeal-launcher", join(home, "bin/squeal"));
  const binary = join(home, "squeal");
  writeFileSync(binary, `#!/bin/sh\n[ "$1" = --version ] && echo ${VERSION} || echo "$@"\n`, {
    mode: 0o755,
  });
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
    ].concat(["--version", VERSION, "--out", env.SQUEAL_RELEASE_SOURCE as string]),
    { env },
  );
  // The installed stable layout, with the shipped 0.1.812 runner.
  const plugin = join(home, ".claude/plugins/cache/hearsay/squeal/0.1.812");
  mkdirSync(join(plugin, "hooks"), { recursive: true });
  mkdirSync(join(plugin, "dist/cli"), { recursive: true });
  for (const file of ["hooks/run", "hooks/hooks.json"])
    copyFileSync(join("plugins/claude-code", file), join(plugin, file));
  for (const file of ["session-start.mjs", "waiter.mjs", "cli/squeal.mjs"])
    writeFileSync(join(plugin, "dist", file), HELD);
  const marks = join(home, "marks");
  mkdirSync(marks);
  let n = 0;
  // Starts a process and waits until its stable entry has loaded.
  const hold = async (args: string[], options: SpawnOptions = {}) => {
    const id = n++;
    const [loaded, go] = [join(marks, `${id}.loaded`), join(marks, `${id}.go`)];
    const child = spawn(args[0] as string, args.slice(1), {
      cwd: home,
      stdio: "ignore",
      ...options,
      env: { ...env, LOADED: loaded, GO: go, ...options.env },
    });
    const exited = new Promise((done) => child.once("exit", done));
    onTestFinished(() => {
      writeFileSync(go, "");
      child.kill();
    });
    for (const until = Date.now() + 15000; !existsSync(loaded); ) {
      expect(Date.now() < until && child.exitCode === null).toBe(true);
      await new Promise((r) => setTimeout(r, 20));
    }
    return {
      pid: child.pid as number,
      loaded,
      release: () => {
        writeFileSync(go, "");
        return exited;
      },
    };
  };
  const install = (extra: NodeJS.ProcessEnv = {}) => {
    const started = Date.now();
    const out = spawnSync(
      "sh",
      [script, "--prerelease", "--version", VERSION, "--yes", "--claude"],
      {
        env: { ...env, ...extra },
        cwd: home,
        encoding: "utf8",
      },
    );
    return { ...out, seconds: (Date.now() - started) / 1000 };
  };
  // Every file and directory a switch publishes, to compare after a refusal.
  const state = () => {
    const read = (path: string) => {
      if (!existsSync(path)) return null;
      try {
        return `link:${readlinkSync(path)}`;
      } catch {
        return readFileSync(path, "utf8");
      }
    };
    const files = [join(home, "bin/squeal"), join(plugin, "hooks/run")]
      .concat([join(plugin, "hooks/hooks.json"), join(home, "state/squeal/installed")])
      .map(read);
    return {
      files,
      native:
        existsSync(env.SQUEAL_NATIVE_HOME as string) &&
        readdirSync(env.SQUEAL_NATIVE_HOME as string),
    };
  };
  const current = join(env.SQUEAL_NATIVE_HOME as string, "current");
  return { home, env, plugin, marks, hold, install, state, current };
}

const node = (entry: string) => ["node", "--disable-warning=ExperimentalWarning", entry];

it("refuses a loaded hook before the stop, changes nothing, then switches after it ends", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const before = f.state();
  const hook = await f.hold([
    join(f.plugin, "hooks/run"),
    ...node(join(f.plugin, "dist/session-start.mjs")),
  ]);
  const refused = f.install();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.seconds).toBeGreaterThan(4.5);
  expect(refused.seconds).toBeLessThan(20);
  expect(refused.stderr).toContain(`PID ${hook.pid}: Squeal 0.1 hook session-start`);
  expect(refused.stderr).toContain("Squeal does not stop them. Nothing changed.");
  expect(refused.stderr).not.toContain("Stop these daemons");
  expect(f.state()).toEqual(before);
  await hook.release();
  const done = f.install();
  expect(done.status, done.stderr).toBe(0);
  expect(readlinkSync(f.current)).toBe(`versions/${VERSION}`);
});

it("refuses a waiter beside the caller but not the caller or an unrelated reader", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const waiter = await f.hold(node(join(f.plugin, "dist/waiter.mjs")), { cwd: f.marks });
  const reader = spawn("tail", ["-f", join(f.plugin, "dist/waiter.mjs")], { stdio: "ignore" });
  onTestFinished(() => void reader.kill());
  // The caller runs from a stable command line: an updater or launcher
  // starting the installer is never refused for itself.
  const caller = `require("node:child_process").spawnSync("sh",[${JSON.stringify(script)},"--prerelease","--version","${VERSION}","--yes","--claude"],{stdio:"inherit"})`;
  const from = (args: string[]) =>
    spawnSync("node", ["-e", `process.exitCode=${caller}.status`, ...args], {
      env: f.env,
      cwd: f.home,
      encoding: "utf8",
    });
  const refused = from([join(f.plugin, "dist/cli/squeal.mjs")]);
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain(`PID ${waiter.pid}: Squeal 0.1 idle waiter`);
  if (process.platform === "linux") expect(refused.stderr).toContain(`in ${f.marks}`);
  expect(refused.stderr).not.toContain(`PID ${reader.pid}:`);
  expect(refused.stderr.match(/PID \d+:/g)).toHaveLength(1);
  await waiter.release();
  const done = from([join(f.plugin, "dist/cli/squeal.mjs")]);
  expect(done.status, done.stderr).toBe(0);
  expect(existsSync(f.current)).toBe(true);
});

it("refuses a writer arriving after the early check and restores the stable install", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const before = f.state();
  const [arrive, arrived, go] = ["arrive", "arrived", "late.go"].map((n) => join(f.marks, n)) as [
    string,
    string,
    string,
  ];
  // Its argv names no stable path until it starts, as a fork of a hook would.
  const arriving = spawn(
    "sh",
    ["-c", 'until [ -e "$ARRIVE" ]; do sleep 0.02; done; exec node "$ENTRY" daemon "$HOME"'],
    {
      env: {
        ...f.env,
        ENTRY: join(f.plugin, "dist/cli/squeal.mjs"),
        ARRIVE: arrive,
        LOADED: arrived,
        GO: go,
      },
      stdio: "ignore",
    },
  );
  const exited = new Promise((done) => arriving.once("exit", done));
  onTestFinished(() => {
    writeFileSync(go, "");
    arriving.kill();
  });
  const env = { ARRIVE: arrive, ARRIVED: arrived, SEALED: join(f.plugin, "hooks/run") };
  const refused = f.install(env);
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain("Stop these daemons");
  expect(refused.stderr).toContain(`PID ${arriving.pid}: Squeal 0.1 command`);
  expect(refused.stderr).toContain("The previous installation was restored.");
  expect(f.state()).toEqual(before);
  writeFileSync(go, "");
  await exited;
  const done = f.install();
  expect(done.status, done.stderr).toBe(0);
  expect(existsSync(f.current)).toBe(true);
});

it("never refuses an entry that was already native before the run", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  expect(f.install().status).toBe(0);
  // Long-lived, with the switched runner as its first stable path.
  const settled = await f.hold(
    [
      "node",
      "--input-type=module",
      "-e",
      "await import(process.env.ENTRY)",
      join(f.plugin, "hooks/run"),
    ],
    { env: { ENTRY: join(f.plugin, "dist/waiter.mjs") } },
  );
  const again = f.install();
  expect(again.status, `${settled.pid} ${again.stderr}`).toBe(0);
});
