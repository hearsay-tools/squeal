// 032-1170: every open 0.1 session of Claude Code keeps an idle waiter, for up
// to 59 minutes, and starts another at each prompt. People keep sessions open
// for days, so install.sh ends the proven ones itself, last of all, and leaves
// every other process alone.
import { copyFileSync, existsSync, mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { fixture, node } from "./install-loaded-fixture.js";

type Fixture = ReturnType<typeof fixture>;
let count = 0;
function lock(f: Fixture) {
  const locks = join(f.home, "repo/.git/squeal/locks");
  mkdirSync(locks, { recursive: true });
  return join(locks, `waiter-${String(++count).padStart(16, "0")}.sqlite`);
}
const waiter = (f: Fixture, env: NodeJS.ProcessEnv = {}) =>
  f.hold([join(f.plugin, "hooks/run"), ...node(join(f.plugin, "dist/waiter.mjs"))], {
    env: { LOCK: lock(f), ...env },
  });

it("switches beside three open sessions and ends just their idle waiters", {
  timeout: 60000,
}, async () => {
  const f = fixture();
  const waiters = [
    await waiter(f),
    await waiter(f),
    // hooks/run then puts a preload before the script.
    await waiter(f, { NODE_USE_ENV_PROXY: "1" }),
  ];
  // The same lock, held by a process that is no waiter of ours.
  const code = `const {DatabaseSync}=require("node:sqlite"),f=require("node:fs");const db=new DatabaseSync(process.env.LOCK);db.exec("BEGIN EXCLUSIVE");f.writeFileSync(process.env.LOADED,"");const t=setInterval(()=>f.existsSync(process.env.GO)&&clearInterval(t),20)`;
  const other = await f.hold(["node", "-e", code], { env: { LOCK: lock(f) } });
  const done = f.install();
  expect(done.status, done.stderr).toBe(0);
  expect(done.seconds).toBeLessThan(12);
  expect(existsSync(f.current)).toBe(true);
  for (const { child, exited } of waiters) {
    await exited;
    // Claude Code wakes a session on exit code 2 only.
    expect([child.exitCode, child.signalCode]).toEqual([null, "SIGTERM"]);
  }
  expect([other.child.exitCode, other.child.signalCode]).toEqual([null, null]);
  // What the open sessions start at their next prompt is the native waiter.
  expect(readFileSync(join(f.plugin, "hooks/run"), "utf8")).toContain("# Native hook");
});

it("ends no waiter when something else refuses the switch", { timeout: 60000 }, async () => {
  const f = fixture();
  const before = f.state();
  const idle = await waiter(f);
  const hook = await f.hold(node(join(f.plugin, "dist/session-start.mjs")));
  const refused = f.install();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain(`PID ${hook.pid}: Squeal 0.1 hook session-start`);
  expect(refused.stderr).not.toContain(`PID ${idle.pid}:`);
  expect([idle.child.exitCode, idle.child.signalCode]).toEqual([null, null]);
  expect(f.state()).toEqual(before);
});

it("does not end a waiter it cannot prove", { timeout: 60000 }, async () => {
  const f = fixture();
  const before = f.state();
  // Our waiter.mjs, but no lock open: this may be anything.
  const bare = await f.hold(node(join(f.plugin, "dist/waiter.mjs")));
  const refused = f.install();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain(`PID ${bare.pid}: Squeal 0.1 idle waiter`);
  expect([bare.child.exitCode, bare.child.signalCode]).toEqual([null, null]);
  expect(f.state()).toEqual(before);
});

// Review of d48333f652: a script that only names our waiter was ended with it.
// The installer cannot place --no-warnings, so it must judge the whole line.
it.each([
  ["a script that reads both files", "--no-warnings", true, "OPEN"],
  ["a script that holds a lock of its own", "--no-warnings", true, "LOCK"],
  ["our waiter with other options", "--no-warnings", false, "LOCK"],
  ["our waiter that only reads a lock", "--disable-warning=ExperimentalWarning", false, "OPEN"],
] as const)("ends nobody beside %s", { timeout: 60000 }, async (_, option, foreign, use) => {
  const f = fixture();
  const before = f.state();
  const held = lock(f);
  const idle = await waiter(f, { LOCK: held });
  const entry = join(f.plugin, "dist/waiter.mjs");
  const script = join(f.home, "inspect.mjs");
  copyFileSync(entry, script);
  const args = foreign ? [script, held, entry] : [entry];
  const other = await f.hold(["node", option, ...args], {
    env: { [use]: use === "OPEN" ? held : lock(f) },
  });
  const refused = f.install();
  expect(refused.status, refused.stderr).toBe(1);
  expect(refused.stderr).toContain(`PID ${other.pid}:`);
  for (const { child } of [idle, other])
    expect([child.exitCode, child.signalCode]).toEqual([null, null]);
  expect(f.state()).toEqual(before);
});
