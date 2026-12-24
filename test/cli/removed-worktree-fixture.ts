// Shared by the removed-worktree installer tests (032-427, 032-449): an
// isolated HOME with a packed release, and a census through the shipped
// installer with an emulated Darwin process table and a fake native daemon
// answering Stats. No process is signalled.
import { execFile, execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:net";
import { join, resolve } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { promisify } from "node:util";
import { expect, onTestFinished } from "vitest";

export const version = "0.2.0-beta.68";
export const script = resolve("install.sh");
export const host = resolve("plugins/claude-code/dist/cli/squeal.mjs");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
export const id = (path: string) => createHash("sha256").update(path).digest("hex").slice(0, 16);

// The processes that name `home` in their command or environment.
function processesOf(home: string) {
  const all = execFileSync("ps", PS, { encoding: "utf8", maxBuffer: 1 << 28 });
  return all
    .split("\n")
    .filter((line) => line.includes(home))
    .map((line) => ({ pid: Number.parseInt(line, 10), command: line.trim().slice(0, 200) }));
}
const PS = ["axeww", "-o", "pid=,command="];

// Waits until nothing runs in `home`. What still runs after 10 s it ends and
// answers, so the test that left it can fail.
export async function leftIn(home: string) {
  for (let i = 0; i < 100 && processesOf(home).length > 0; i++) await delay(100);
  const left = processesOf(home);
  for (const { pid } of left)
    try {
      process.kill(pid, "SIGKILL");
    } catch {}
  return left;
}

// Squeal kills a run whose files change, and no cleanup runs then. The guard
// sees the pipe close with the worker and ends what `home` still runs. It
// reads the path from the pipe, so it does not name `home` itself, and acts on
// a whole path only: an empty one would match every process.
function guarded(home: string) {
  const guard = spawn(
    "/bin/sh",
    [
      "-c",
      `read -r home; cat >/dev/null
case $home in */sq-427-??????) ;; *) exit 1 ;; esac
for i in 1 2 3; do
  ps ${PS.join(" ")} | grep -F "$home" | while read -r pid _; do kill -9 "$pid"; done
  sleep 1
done
rm -rf "$home"`,
    ],
    { detached: true, stdio: ["pipe", "ignore", "ignore"], env: { PATH: "/usr/bin:/bin" } },
  );
  guard.unref();
  guard.stdin.write(`${home}\n`);
  return guard.stdin;
}

// An isolated HOME with a packed release to install.
export function base() {
  const home = realpathSync(mkdtempSync("/tmp/sq-427-"));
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
    SQUEAL_NATIVE_HOME: join(home, "native"),
    SQUEAL_RUNNER_HOST: host,
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${tools}:/usr/bin:/bin`,
  };
  const assets = join(home, "assets");
  for (const dir of [tools, env.TMPDIR, env.XDG_RUNTIME_DIR, env.SQUEAL_BIN_DIR])
    mkdirSync(dir, { mode: 0o700 });
  symlinkSync(process.execPath, join(tools, "node"));
  // The TypeScript build to roll back to: this checkout's plugin bundle.
  const launcher = join(env.SQUEAL_BIN_DIR, "squeal");
  writeFileSync(
    launcher,
    `#!/bin/sh\n# squeal-launcher format 10\nexec node --disable-warning=ExperimentalWarning '${host}' "$@"\n`,
    { mode: 0o755 },
  );
  const binary = join(home, "packed");
  writeFileSync(binary, `#!/bin/sh\nif [ "$1" = --version ]; then echo ${version}; fi\n`, {
    mode: 0o755,
  });
  execFileSync(
    process.execPath,
    ["--import", "tsx", "scripts/package-rust-bundle.ts", "--binary", binary].concat([
      "--target",
      target,
      "--version",
      version,
      "--out",
      assets,
    ]),
    { env },
  );
  const run = (...args: string[]) =>
    execFileSync("sh", [script, ...args], {
      env: { ...env, SQUEAL_RELEASE_SOURCE: assets },
      cwd: home,
      encoding: "utf8",
      stdio: "pipe",
    });
  // Stop what a test started before its HOME goes. Its processes run on when
  // no `stop` reached them, so one that is left ends here and fails the test.
  const cleanups: (() => void)[] = [];
  const guard = guarded(home);
  onTestFinished(async () => {
    for (const cleanup of cleanups)
      try {
        cleanup();
      } catch {}
    const left = await leftIn(home);
    rmSync(home, { recursive: true, force: true });
    guard.end();
    expect(left, "processes that outlived their test").toEqual([]);
  }, 60000);
  return { home, env, tools, assets, launcher, run, cleanups };
}

type Paths = { home: string; main: string; gone: string; env: Record<string, string> };
export type Census = {
  // Fill the clone's store directory.
  store: (dir: string, gone: string) => void;
  // Shape the clone and the linked worktree after `git init`.
  setup?: (paths: Paths) => void;
  // Confirm, so a passing census goes on to the stop.
  yes?: boolean;
  // A shell command run in HOME by the second census, the stop's, before it scans.
  second?: string;
};

// The installer's census of one fake native daemon in `work tree`'s clone
// that registers `work tree` and `gone tree`. The store files stay as made.
export async function census({ store, setup, yes, second }: Census) {
  const { home, env, assets, launcher } = base();
  const main = join(home, "work tree");
  const common = join(main, ".git");
  mkdirSync(main);
  execFileSync("git", ["init", "-q"], { cwd: main, env });
  const gone = join(home, "gone tree");
  setup?.({ home, main, gone, env });
  const dir = join(common, "squeal");
  mkdirSync(dir);
  store(dir, gone);
  const preload = join(home, "darwin.cjs");
  writeFileSync(
    preload,
    `Object.defineProperty(process, 'platform', {value:'darwin'});
const {HOME, SQ_SECOND} = process.env;
const exe = HOME+'/My App/bin/squeal';
const args = exe+' daemon ./work tree';
const cp = require('node:child_process');
const exec = cp.execFileSync;
let scans = 0;
cp.execFileSync = (cmd, argv, options) => {
  if (cmd==='ps' && argv.includes('-U')) {
    if (++scans===2 && SQ_SECOND) exec('sh', ['-c', SQ_SECOND], {cwd: HOME});
    return '4242 '+args;
  }
  if (cmd!=='ps' && cmd!=='/usr/sbin/lsof') return exec(cmd, argv, options);
  const field = argv.includes('cwd') ? 'cwd' : argv.at(-1);
  return {'comm=':exe, 'args=':args, 'command=':args+' HOME='+HOME,
    '-Fn':'n'+HOME+'/work tree/.git/squeal/daemon-lifetime.lock', cwd:'n'+HOME}[field];
};
process.kill = (pid, signal) => {
  if (pid!==4242 || signal!==0) throw Error('unexpected signal');
  return true;
};`,
  );
  const sockets = join(env.XDG_RUNTIME_DIR, "squeal");
  mkdirSync(sockets, { mode: 0o700 });
  const frame = (value: unknown) => {
    const body = Buffer.from(JSON.stringify(value));
    const header = Buffer.alloc(4);
    header.writeUInt32BE(body.length);
    return Buffer.concat([header, body]);
  };
  const rows = [
    { worktree: id(main), phase: "active", registration: "a".repeat(32) },
    { worktree: id(gone), phase: "active", registration: "b".repeat(32) },
  ];
  const server = createServer((socket) => {
    socket.write(frame([1, version, id(common), "server", "ready"]));
    socket.once("data", () => {
      socket.end(frame([1, "server", true, { pid: 4242, server: "server", roots: rows }]));
    });
  });
  server.listen(join(sockets, `squeal-${id(common)}.sock`));
  onTestFinished(() => {
    server.close();
  });
  await once(server, "listening");
  const files = () => readdirSync(dir).sort();
  const bytes = () => files().map((name) => readFileSync(join(dir, name), "base64"));
  const before = { files: files(), bytes: bytes() };
  const args = ["--native", "--version", version, "--pi"].concat(yes ? ["--yes"] : []);
  let stderr = "";
  try {
    await promisify(execFile)("sh", [script, ...args], {
      cwd: home,
      env: {
        ...env,
        SQUEAL_RELEASE_SOURCE: assets,
        NODE_OPTIONS: `--require=${preload}`,
        ...(second ? { SQ_SECOND: second } : {}),
      },
    });
  } catch (e) {
    stderr = String((e as { stderr?: string }).stderr);
  }
  // No sidecar created, removed or rewritten by the census.
  expect(files()).toEqual(before.files);
  expect(bytes()).toEqual(before.bytes);
  return { stderr, home, main, gone, env, launcher, files: before.files };
}
