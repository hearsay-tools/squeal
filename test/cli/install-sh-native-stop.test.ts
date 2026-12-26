// 032-450: install.sh stops a native daemon with a verified Shutdown, never a
// signal. SIGTERM ended the daemon before it released its remote machines, so a
// rollback left both guests leased. An emulated Darwin census and a fake native
// endpoint drive each answer; the preload throws on any signal, so a fallback
// fails the test. A refusal, a lost reply, a changed endpoint or the budget
// refuses the switch, even when the PID exits, and leaves every file unchanged.
import { execFile, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { createServer, type Server, type Socket } from "node:net";
import { join, resolve } from "node:path";
import { promisify } from "node:util";
import { expect, it, onTestFinished } from "vitest";

const version = "0.2.0-beta.147";
const script = resolve("install.sh");
const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
const target = `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`;
const id = (path: string) => createHash("sha256").update(path).digest("hex").slice(0, 16);
const STATS = 7;
const SHUTDOWN = 8;
const FAILED = 6; // Refusal::Failed
const INVALID = 2; // Refusal::Invalid

function frame(value: unknown) {
  const body = Buffer.from(JSON.stringify(value));
  const header = Buffer.alloc(4);
  header.writeUInt32BE(body.length);
  return Buffer.concat([header, body]);
}

type Endpoint = {
  // The incarnation and version greeting the n-th connection (from 0).
  hello?: (n: number) => [incarnation: string, version: string];
  // After the n-th Stats reply (from 1).
  afterStats?: (n: number, f: Fake) => void;
  // The Shutdown request; the default never answers.
  shutdown?: (
    ctx: { socket: Socket; reply: (ok: boolean, data: unknown) => void },
    f: Fake,
  ) => void;
};
// The installer's clock runs this much faster, for the cases that use up time.
const FAST = 10;
type Fake = { exit: () => void; server: Server; path: string };

// An isolated HOME, a packed native release and a fake daemon at PID 4242.
async function daemon(endpoint: Endpoint, speed = 1) {
  const home = realpathSync(mkdtempSync("/tmp/sq-450-"));
  onTestFinished(() => rmSync(home, { recursive: true, force: true }));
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
    GIT_NO_REPLACE_OBJECTS: "1",
    PATH: `${join(home, "tools")}:/usr/bin:/bin`,
  };
  for (const dir of ["tools", "tmp", "run", "bin"]) mkdirSync(join(home, dir), { mode: 0o700 });
  symlinkSync(process.execPath, join(home, "tools", "node"));
  const binary = join(home, "packed");
  writeFileSync(binary, `#!/bin/sh\nif [ "$1" = --version ]; then echo ${version}; fi\n`, {
    mode: 0o755,
  });
  const assets = join(home, "assets");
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
  const main = join(home, "work tree");
  const common = join(main, ".git");
  mkdirSync(main);
  execFileSync("git", ["init", "-q"], { cwd: main, env });
  mkdirSync(join(common, "squeal"));
  // `exited` ends PID 4242 for every later census and liveness check.
  const preload = join(home, "darwin.cjs");
  writeFileSync(
    preload,
    `Object.defineProperty(process, 'platform', {value:'darwin'});
const fs = require('node:fs');
const {HOME} = process.env;
const [now, timer, began] = [Date.now, setTimeout, Date.now()];
Date.now = () => began+(now()-began)*${speed};
globalThis.setTimeout = (run, ms, ...args) => timer(run, ms/${speed}, ...args);
const gone = () => fs.existsSync(HOME+'/exited');
const exe = HOME+'/My App/bin/squeal';
const args = exe+' daemon ./work tree';
const cp = require('node:child_process');
const exec = cp.execFileSync;
cp.execFileSync = (cmd, argv, options) => {
  if (cmd==='ps' && argv.includes('-U')) return gone() ? '' : '4242 '+args;
  if (cmd!=='ps' && cmd!=='/usr/sbin/lsof') return exec(cmd, argv, options);
  if (gone()) throw Object.assign(Error('no process'), {code:'ESRCH'});
  const field = argv.includes('cwd') ? 'cwd' : argv.at(-1);
  return {'comm=':exe, 'args=':args, 'command=':args+' HOME='+HOME,
    '-Fn':'n'+HOME+'/work tree/.git/squeal/daemon-lifetime.lock', cwd:'n'+HOME}[field];
};
process.kill = (pid, signal) => {
  if (pid!==4242 || signal!==0) throw Error('unexpected signal '+signal);
  if (gone()) throw Object.assign(Error('kill ESRCH'), {code:'ESRCH'});
  return true;
};`,
  );
  const sockets = join(env.XDG_RUNTIME_DIR, "squeal");
  mkdirSync(sockets, { mode: 0o700 });
  const path = join(sockets, `squeal-${id(common)}.sock`);
  const rows = [{ worktree: id(main), phase: "active", registration: "a".repeat(32) }];
  const shutdowns: unknown[][] = [];
  let connections = 0;
  let stats = 0;
  const server = createServer((socket) => {
    const [incarnation, greeting] = endpoint.hello?.(connections) ?? ["server", version];
    connections++;
    socket.write(frame([1, greeting, id(common), incarnation, "ready"]));
    let data = Buffer.alloc(0);
    socket.on("data", (chunk) => {
      data = Buffer.concat([data, chunk]);
      if (data.length < 4 || data.length < 4 + data.readUInt32BE(0)) return;
      const tag = data[4];
      const body = JSON.parse(data.subarray(5, 4 + data.readUInt32BE(0)).toString());
      const reply = (ok: boolean, value: unknown) => socket.end(frame([1, incarnation, ok, value]));
      if (tag === STATS) {
        // Before the answer: a client that has it can connect at once.
        endpoint.afterStats?.(++stats, fake);
        reply(true, { pid: 4242, server: incarnation, roots: rows });
      } else if (tag === SHUTDOWN) {
        shutdowns.push(body);
        endpoint.shutdown?.({ socket, reply }, fake);
      } else socket.destroy();
    });
  });
  const fake: Fake = { exit: () => writeFileSync(join(home, "exited"), ""), server, path };
  server.listen(path);
  onTestFinished(() => {
    server.close();
  });
  await once(server, "listening");
  // Every file the switch could change: launchers, native home, hooks, state.
  const files = () =>
    readdirSync(home, { recursive: true, encoding: "utf8" })
      .filter((p) => !/^(run|tmp|assets|tools|exited)(\/|$)/.test(p))
      .map((p) => join(home, p))
      .filter((p) => statSync(p).isFile())
      .sort()
      .map((p) => [p, readFileSync(p, "base64")]);
  const before = files();
  const current = join(env.SQUEAL_NATIVE_HOME, "current");
  let said = "";
  const install = async () => {
    try {
      const done = await promisify(execFile)(
        "sh",
        [script, "--native", "--version", version, "--pi", "--yes"],
        {
          cwd: home,
          env: { ...env, SQUEAL_RELEASE_SOURCE: assets, NODE_OPTIONS: `--require=${preload}` },
          timeout: 40000,
        },
      );
      said = done.stdout;
      return "";
    } catch (e) {
      return String((e as { stderr?: string }).stderr);
    }
  };
  // A refusal activates nothing and leaves every file as it was.
  const refused = (stderr: string, message: string) => {
    expect(stderr).toContain(message);
    expect(stderr).not.toContain("unexpected signal");
    expect(existsSync(current)).toBe(false);
    expect(files()).toEqual(before);
  };
  return {
    install,
    refused,
    said: () => said,
    current,
    shutdowns,
    exited: () => existsSync(join(home, "exited")),
  };
}

const drained = { drained: true, writers: {} };
type Reply = (ok: boolean, data: unknown) => void;

it("asks the verified incarnation to drain and switches after it exits", {
  timeout: 60000,
}, async () => {
  const f = await daemon({
    shutdown: ({ reply }, fake) => {
      reply(true, drained);
      setTimeout(fake.exit, 300);
    },
  });
  expect(await f.install()).toBe("");
  expect(readlinkSync(f.current)).toBe(`versions/${version}`);
  expect(f.shutdowns).toHaveLength(1);
  const [v, sent, , incarnation, expires, params] = f.shutdowns[0] ?? [];
  expect([v, sent, incarnation, params]).toEqual([1, version, "server", null]);
  // The request carries the remaining stop budget, at most 60 s.
  expect(expires).toBeLessThanOrEqual(Date.now() + 60000);
  expect(f.said()).not.toContain("Waiting");
});

// 0.2.0-beta.135 needed 41 s once, and a rollback gave up after 15 s.
it("waits for a daemon that needs long to close its store, and says so once", {
  timeout: 60000,
}, async () => {
  const f = await daemon(
    {
      shutdown: ({ reply }, fake) => {
        setTimeout(() => reply(true, drained), 45000 / FAST);
        setTimeout(fake.exit, 50000 / FAST);
      },
    },
    FAST,
  );
  expect(await f.install()).toBe("");
  expect(readlinkSync(f.current)).toBe(`versions/${version}`);
  expect(f.said().match(/Waiting for .*/g)).toEqual([
    "Waiting for Squeal's daemon to end: it saves its results and lets go of remote machines. This can take up to a minute.",
  ]);
});

// Each answer arrives, and the PID exits, after the request was sent.
it.each([
  ["a refusal", (r: Reply) => r(false, FAILED), "shutdown refused by PID 4242 (6)"],
  ["an old daemon's Invalid", (r: Reply) => r(false, INVALID), "shutdown refused by PID 4242 (2)"],
  [
    "cleanupFailed",
    (r: Reply) => r(true, { ...drained, cleanupFailed: true }),
    "daemon cleanup failed: PID 4242",
  ],
  [
    "failed",
    (r: Reply) => r(true, { ...drained, failed: true }),
    "daemon cleanup failed: PID 4242",
  ],
  ["an ack without drained", (r: Reply) => r(true, {}), "daemon cleanup failed: PID 4242"],
])("refuses %s even though the daemon exits", { timeout: 60000 }, async (_, answer, message) => {
  const f = await daemon({
    shutdown: ({ reply }, fake) => {
      fake.exit();
      answer(reply);
    },
  });
  f.refused(await f.install(), message);
  expect(f.shutdowns).toHaveLength(1);
  expect(f.exited()).toBe(true);
});

it("refuses a connection lost after the request, though the PID is gone", {
  timeout: 60000,
}, async () => {
  const f = await daemon({
    shutdown: ({ socket }, fake) => {
      fake.exit();
      socket.destroy();
    },
  });
  f.refused(await f.install(), "cannot stop native daemon PID 4242: no shutdown reply");
  expect(f.shutdowns).toHaveLength(1);
});

it("refuses a drained daemon that does not exit within the budget, sending no signal", {
  timeout: 60000,
}, async () => {
  const f = await daemon({ shutdown: ({ reply }) => reply(true, drained) }, FAST);
  const started = Date.now();
  f.refused(await f.install(), "timed out stopping 4242");
  expect(Date.now() - started).toBeLessThan(30000);
  expect(f.shutdowns).toHaveLength(1);
});

it("refuses a daemon that never answers the request within the budget", {
  timeout: 60000,
}, async () => {
  const f = await daemon({}, FAST);
  f.refused(await f.install(), "timed out stopping 4242");
  expect(f.shutdowns).toHaveLength(1);
});

// The census probes three times: discovery, the stop's own scan, the recheck.
it.each([
  ["incarnation", (): [string, string] => ["other", version]],
  ["version", (): [string, string] => ["server", "0.2.0-beta.6"]],
])(
  "sends nothing when the endpoint's %s changed after the recheck",
  {
    timeout: 60000,
  },
  async (_, changed) => {
    const f = await daemon({ hello: (n) => (n >= 3 ? changed() : ["server", version]) });
    f.refused(await f.install(), "daemon changed: 4242");
    expect(f.shutdowns).toHaveLength(0);
  },
);

it("refuses a live daemon whose endpoint disappeared after the recheck", {
  timeout: 60000,
}, async () => {
  const f = await daemon({ afterStats: (n, fake) => n === 3 && fake.server.close() });
  f.refused(await f.install(), "cannot stop native daemon PID 4242: no socket");
  expect(f.shutdowns).toHaveLength(0);
});

it("skips a daemon that exited, endpoint and all, before the request", {
  timeout: 60000,
}, async () => {
  const f = await daemon({
    afterStats: (n, fake) => {
      if (n !== 3) return;
      fake.exit();
      fake.server.close();
    },
  });
  expect(await f.install()).toBe("");
  expect(readlinkSync(f.current)).toBe(`versions/${version}`);
  expect(f.shutdowns).toHaveLength(0);
});
