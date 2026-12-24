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
import { leftIn } from "./removed-worktree-fixture.js";

const script = resolve("install.sh");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const VERSION = "0.2.0-beta.59";
// A loaded stable entry: it marks itself loaded, then holds until released.
// With CALL it is a stable command running the installer (an updater).
const HELD = `import { existsSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
const { LOADED, GO, CALL } = process.env;
if (CALL) process.exit(spawnSync("sh", JSON.parse(CALL), { stdio: "inherit" }).status);
if (LOADED) writeFileSync(LOADED, String(process.pid));
for (const until = Date.now() + 60000; GO && !existsSync(GO) && Date.now() < until; )
  await new Promise((r) => setTimeout(r, 20));
`;
// The native stub. Its Codex stop-slow holds, as a slow native hook does. A
// shell that holds ends by itself after a minute or without its HOME: its
// parent can go first, and then nothing else ends it.
const NATIVE = `#!/bin/sh
[ "$1" = --version ] && echo ${VERSION} && exit
if [ "$3" = stop-slow ] && [ -n "\${GO-}" ]; then
  : > "$LOADED"; i=0
  while [ ! -e "$GO" ] && [ -d "$HOME" ] && [ $i -lt 3000 ]; do sleep 0.02; i=$((i+1)); done
fi
echo "$@"
`;
const ARGS = ["--prerelease", "--version", VERSION, "--yes", "--claude", "--codex"];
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
  onTestFinished(async () => {
    const left = await leftIn(home);
    rmSync(home, { recursive: true, force: true });
    expect(left, "processes that outlived their test").toEqual([]);
  }, 60000);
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
    // Spaces in the stable cache path and, below, in a Node executable path.
    CLAUDE_CONFIG_DIR: join(home, "claude config"),
    CODEX_HOME: join(home, "codex"),
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR, env.SQUEAL_BIN_DIR] as string[])
    mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  mkdirSync(join(home, "my app"));
  symlinkSync(process.execPath, join(home, "my app/node"));
  writeFileSync(join(tools, "ps"), PS, { mode: 0o755 });
  copyFileSync("plugins/claude-code/bin/squeal-launcher", join(home, "bin/squeal"));
  const binary = join(home, "squeal");
  writeFileSync(binary, NATIVE, { mode: 0o755 });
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
  const plugin = join(env.CLAUDE_CONFIG_DIR as string, "plugins/cache/hearsay/squeal/0.1.812");
  mkdirSync(join(plugin, "hooks"), { recursive: true });
  mkdirSync(join(plugin, "dist/cli"), { recursive: true });
  for (const file of ["hooks/run", "hooks/hooks.json"])
    copyFileSync(join("plugins/claude-code", file), join(plugin, file));
  for (const file of ["session-start.mjs", "waiter.mjs", "cli/squeal.mjs"])
    writeFileSync(join(plugin, "dist", file), HELD);
  // A Codex adapter, whose stop-slow forwarder the switch makes native.
  const codex = join(env.CODEX_HOME as string, "plugins/cache/hearsay/squeal/1.0.4");
  mkdirSync(join(codex, "hooks"), { recursive: true });
  mkdirSync(join(codex, "dist"));
  copyFileSync("plugins/codex/hooks/hooks.json", join(codex, "hooks/hooks.json"));
  copyFileSync("plugins/codex/dist/stop-slow.mjs", join(codex, "dist/stop-slow.mjs"));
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
    const out = spawnSync("sh", [script, ...ARGS], {
      env: { ...env, ...extra },
      cwd: home,
      encoding: "utf8",
    });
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
  return { home, env, plugin, codex, marks, hold, install, state, current };
}

const node = (entry: string) => ["node", "--disable-warning=ExperimentalWarning", entry];

it("refuses loaded hooks before the stop, changes nothing, then switches after they end", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const before = f.state();
  const run = join(f.plugin, "hooks/run");
  const runner = await f.hold([run, ...node(join(f.plugin, "dist/session-start.mjs"))]);
  // A Node executable whose path has spaces, as under an application folder.
  const spaced = await f.hold([join(f.home, "my app/node"), join(f.plugin, "dist/waiter.mjs")]);
  const refused = f.install();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.seconds).toBeGreaterThan(4.5);
  expect(refused.seconds).toBeLessThan(20);
  expect(refused.stderr).toContain(`PID ${runner.pid}: Squeal 0.1 hook session-start`);
  expect(refused.stderr).toContain(`PID ${spaced.pid}: Squeal 0.1 idle waiter`);
  expect(refused.stderr).toContain("Squeal does not stop them. Nothing changed.");
  expect(refused.stderr).not.toContain("Stop these daemons");
  expect(f.state()).toEqual(before);
  await runner.release();
  await spaced.release();
  const done = f.install();
  expect(done.status, done.stderr).toBe(0);
  // Nothing to wait for: no bounded wait.
  expect(done.seconds).toBeLessThan(4);
  expect(readlinkSync(f.current)).toBe(`versions/${VERSION}`);
});

it("refuses a waiter beside the caller, never the caller itself or data naming a hook", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const waiter = await f.hold(node(join(f.plugin, "dist/waiter.mjs")), { cwd: f.marks });
  const reader = spawn("tail", ["-f", join(f.plugin, "dist/waiter.mjs")], { stdio: "ignore" });
  onTestFinished(() => void reader.kill());
  // A path after -e code is data for that code. Darwin's ps cannot place
  // it, so there it counts.
  const hold = `const f=require("node:fs");f.writeFileSync(process.env.LOADED,"");const t=setInterval(()=>f.existsSync(process.env.GO)&&clearInterval(t),20)`;
  const data = await f.hold(["node", "-e", hold, join(f.plugin, "dist/stop.mjs")]);
  // The caller is a stable command, as an updater starting the installer is.
  const call = JSON.stringify([script, ...ARGS]);
  const from = () =>
    spawnSync("node", [join(f.plugin, "dist/cli/squeal.mjs")], {
      env: { ...f.env, CALL: call },
      cwd: f.home,
      encoding: "utf8",
    });
  const refused = from();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain(`PID ${waiter.pid}: Squeal 0.1 idle waiter`);
  const listed = refused.stderr.match(/PID \d+:/g);
  if (process.platform === "linux") {
    expect(refused.stderr).toContain(`in ${f.marks}`);
    expect(listed).toHaveLength(1);
  } else expect(listed).toHaveLength(2);
  expect(refused.stderr).not.toContain(`PID ${reader.pid}:`);
  await waiter.release();
  await data.release();
  const done = from();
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
    [
      "-c",
      'i=0; until [ -e "$ARRIVE" ]; do [ -d "$HOME" ] && [ $i -lt 3000 ] || exit; sleep 0.02; i=$((i+1)); done; exec node "$ENTRY" daemon "$HOME"',
    ],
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
  const refused = f.install({
    ARRIVE: arrive,
    ARRIVED: arrived,
    SEALED: join(f.plugin, "hooks/run"),
  });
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

it("never refuses a hook whose entry was already native before the run", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  expect(f.install().status).toBe(0);
  // A Codex stop-slow forwarder waiting on its native hook.
  const slow = await f.hold(node(join(f.codex, "dist/stop-slow.mjs")));
  const again = f.install();
  expect(again.status, `${slow.pid} ${again.stderr}`).toBe(0);
  expect(again.seconds).toBeLessThan(4);
});
