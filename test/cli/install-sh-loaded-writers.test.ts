// 032-446 (ADR 0006 decision 6): a stable hook, waiter or command that is
// already running keeps its old code after the files switch. install.sh must
// refuse while one runs, before the stop and again after sealing the hooks,
// restore everything on a late refusal, and switch once they have ended.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, readlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it, onTestFinished } from "vitest";
import { ARGS, fixture, node, script, VERSION } from "./install-loaded-fixture.js";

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
