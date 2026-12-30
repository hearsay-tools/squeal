// The installed stable layout in a HOME of its own, with entries that hold until
// a test releases them, for the tests of install.sh beside running stable code.
import { execFileSync, type SpawnOptions, spawn, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { expect, onTestFinished } from "vitest";
import { madeHome } from "../helpers/made-home.js";

export const script = resolve("install.sh");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
export const VERSION = "0.2.0-beta.104";
// A loaded stable entry: it marks itself loaded, then holds until released.
// With CALL it is a stable command running the installer (an updater).
const HELD = `import { existsSync, openSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
const { LOADED, GO, CALL, LOCK, OPEN } = process.env;
// The lock an idle waiter holds while it waits.
const { DatabaseSync } = await import("node:sqlite");
const db = LOCK && new DatabaseSync(LOCK);
if (db) db.exec("BEGIN EXCLUSIVE");
if (OPEN) openSync(OPEN, "r");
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
export const ARGS = ["--prerelease", "--version", VERSION, "--yes", "--claude", "--codex"];
// The first ps after the hooks are sealed is the final check's. Let a writer
// arrive exactly then, after the early check and the stop have passed.
const PS = `#!/bin/sh
if [ -n "\${ARRIVE-}" ] && [ ! -e "$ARRIVE" ] && grep -q '# Native hook' "$SEALED" 2>/dev/null; then
  : > "$ARRIVE"; i=0
  until [ -e "$ARRIVED" ] || [ $i -ge 500 ]; do sleep 0.02; i=$((i+1)); done
fi
PATH=/usr/bin:/bin exec ps "$@"
`;

export function fixture() {
  const { home, runtime, close } = madeHome("sq-446-");
  onTestFinished(async () => {
    expect(await close(), "processes that outlived their test").toEqual([]);
  }, 60000);
  const tools = join(home, "tools");
  const env: NodeJS.ProcessEnv = {
    HOME: home,
    XDG_DATA_HOME: join(home, "data"),
    XDG_STATE_HOME: join(home, "state"),
    XDG_CONFIG_HOME: join(home, "config"),
    XDG_CACHE_HOME: join(home, "cache"),
    XDG_RUNTIME_DIR: runtime,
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
      child,
      exited,
      pid: child.pid as number,
      loaded,
      release: () => {
        writeFileSync(go, "");
        return exited;
      },
    };
  };
  const install = (extra: NodeJS.ProcessEnv = {}, args = ARGS) => {
    const started = Date.now();
    const out = spawnSync("sh", [script, ...args], {
      env: { ...env, ...extra },
      cwd: home,
      encoding: "utf8",
    });
    return { ...out, seconds: (Date.now() - started) / 1000 };
  };
  const rollback = () => install({}, ["--rollback", "--yes"]);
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
  return { home, env, plugin, codex, marks, hold, install, rollback, state, current };
}

export const node = (entry: string) => ["node", "--disable-warning=ExperimentalWarning", entry];
