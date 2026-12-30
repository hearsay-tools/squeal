// 032-1236: the 0.1 daemon of a deleted worktree lets go of its lock and then
// ends. install.sh, looking in between, waits for it and lists again.
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readlinkSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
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

async function beside(linger: number) {
  const f = fixture();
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
  const status = await new Promise((done) => child.once("close", done));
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
