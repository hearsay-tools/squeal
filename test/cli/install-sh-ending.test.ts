// 032-1236: the 0.1 daemon of a deleted worktree lets go of its lock and then
// ends. install.sh, looking in between, waits for it and lists again. A clone
// that is renamed meanwhile, with a daemon that still serves it, refuses.
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readlinkSync,
  realpathSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { expect, it, onTestFinished, vi } from "vitest";
import { ARGS, fixture, node, script, VERSION } from "./install-loaded-fixture.js";

// Holds the daemon's lock until it is told, then lives on without it.
const DAEMON = `import { closeSync, existsSync, openSync, writeFileSync } from "node:fs";
const { LOCK, LOADED, LET_GO, FREE, LINGER } = process.env;
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const fd = openSync(LOCK, "r");
writeFileSync(LOADED, "");
for (const until = Date.now() + 60000; !existsSync(LET_GO) && Date.now() < until; ) await wait(5);
closeSync(fd);
writeFileSync(FREE, "");
await wait(Number(LINGER));
`;
// The second look at the process list comes just after it let go.
const PS = `#!/bin/sh
case "$*" in *pid=,args=*)
  if [ -e "$HOME/marks/listed" ]; then
    : > "$HOME/marks/let-go"; i=0
    until [ -e "$HOME/marks/free" ] || [ $i -ge 500 ]; do sleep 0.02; i=$((i+1)); done
  else : > "$HOME/marks/listed"; fi ;;
esac
PATH=/usr/bin:/bin exec ps "$@"
`;

const native = resolve("rust/target/debug/squeal");

/** A native daemon of a second clone, and that clone's new name for it. */
async function neighbour(f: ReturnType<typeof fixture>) {
  const made = join(f.home, "other");
  execFileSync("git", ["init", "-q", made], { env: f.env });
  const root = realpathSync(made);
  writeFileSync(join(root, "squeal.config.json"), "{}");
  const child = spawn(native, ["--serve-live", join(root, ".git")], {
    cwd: root,
    stdio: "ignore",
    env: { ...f.env, SQUEAL_RUNNER_HOST: resolve("plugins/claude-code/dist/cli/squeal.mjs") },
  });
  const ended = new Promise((done) => child.once("exit", done));
  onTestFinished(async () => {
    child.kill("SIGKILL");
    await ended;
  });
  const sockets = join(f.env.XDG_RUNTIME_DIR as string, "squeal");
  await vi.waitFor(
    () => expect(readdirSync(sockets).some((name) => name.endsWith(".sock"))).toBe(true),
    { timeout: 10000 },
  );
  const moved = join(realpathSync(f.home), "moved");
  return {
    pid: child.pid,
    root,
    moved,
    // Frozen: a daemon that runs sees the new name and ends within seconds.
    rename: () => {
      child.kill("SIGSTOP");
      renameSync(root, moved);
    },
  };
}

async function beside(
  linger: number,
  f = fixture(),
  meanwhile: () => Promise<void> = async () => {},
) {
  writeFileSync(join(f.home, "tools/ps"), PS, { mode: 0o755 });
  writeFileSync(join(f.plugin, "dist/cli/squeal.mjs"), DAEMON);
  const made = join(f.home, "repo");
  execFileSync("git", ["init", "-q", made], { env: f.env });
  const root = realpathSync(made);
  const locks = join(root, ".git/squeal/locks");
  mkdirSync(locks, { recursive: true });
  const id = createHash("sha256").update(root).digest("hex").slice(0, 16);
  const lock = join(locks, `${id}.sqlite`);
  writeFileSync(lock, "");
  const daemon = await f.hold([...node(join(f.plugin, "dist/cli/squeal.mjs")), "daemon", root], {
    env: {
      LOCK: lock,
      LET_GO: join(f.marks, "let-go"),
      FREE: join(f.marks, "free"),
      LINGER: String(linger),
    },
  });
  const before = f.state();
  // Not in step: only a running event loop reaps the daemon, and macOS counts
  // a process that nobody reaped as alive.
  const child = spawn("sh", [script, ...ARGS], {
    env: f.env,
    cwd: f.home,
    stdio: ["ignore", "ignore", "pipe"],
  });
  let stderr = "";
  child.stderr.setEncoding("utf8").on("data", (text) => {
    stderr += text;
  });
  const ended = new Promise((done) => child.once("close", done));
  await meanwhile();
  const status = await ended;
  return { f, before, daemon, out: { status, stderr } };
}

it("waits for a daemon that is ending, lists again and switches", { timeout: 60000 }, async () => {
  const { f, daemon, out } = await beside(1500);
  expect(out.status, out.stderr).toBe(0);
  expect(out.stderr).toContain(`TS daemon PID ${daemon.pid}: `);
  expect(out.stderr).toContain("daemon list changed; retrying (2/3)");
  expect(readlinkSync(f.current)).toBe(`versions/${VERSION}`);
});

it("refuses beside a daemon that only let go of its lock", { timeout: 60000 }, async () => {
  const { f, before, out } = await beside(30000);
  expect(out.status, out.stderr).toBe(1);
  expect(out.stderr).toContain("daemon list changed; retry");
  expect(f.state()).toEqual(before);
});

it.skipIf(!existsSync(native))(
  "refuses when another clone is renamed while it waits",
  { timeout: 60000 },
  async () => {
    const f = fixture();
    const other = await neighbour(f);
    const { before, out } = await beside(3000, f, async () => {
      const free = () => expect(existsSync(join(f.marks, "free"))).toBe(true);
      await vi.waitFor(free, { timeout: 30000 });
      await new Promise((done) => setTimeout(done, 1500)); // It has listed them and waits.
      other.rename();
    });
    expect(out.stderr).toContain(`Rust clone daemon PID ${other.pid}: ${other.root}`);
    expect(out.status, out.stderr).toBe(1);
    expect(out.stderr).toMatch(/moved during the switch|its repository is now at/);
    expect(f.state()).toEqual(before);
  },
);

// Such as during the question, after which it lists the daemons again.
it.skipIf(!existsSync(native))(
  "refuses beside a daemon whose clone was renamed before",
  { timeout: 60000 },
  async () => {
    const f = fixture();
    const other = await neighbour(f);
    other.rename();
    const before = f.state();
    const out = f.install();
    expect(out.status, out.stderr).toBe(1);
    expect(out.stderr).toContain(`PID ${other.pid}: Rust clone daemon ${other.root}/.git: `);
    expect(out.stderr).toContain(`its repository is now at ${other.moved}.`);
    expect(f.state()).toEqual(before);
  },
);
