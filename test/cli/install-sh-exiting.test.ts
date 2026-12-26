// 032-687: Linux can deny environ while stat still shows a live process.
import { copyFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { fixture, node } from "./install-loaded-fixture.js";

it.runIf(process.platform === "linux")(
  "rechecks an exiting process but refuses a live denial",
  {
    timeout: 60000,
  },
  async () => {
    const f = fixture();
    const entry = join(f.home, "squeal.mjs");
    copyFileSync(join(f.plugin, "dist/cli/squeal.mjs"), entry);
    const installed = f.install();
    expect(installed.status, installed.stderr).toBe(0);
    const before = f.state();
    const child = await f.hold([...node(entry), "daemon", f.home]);
    const preload = join(f.home, "exit.cjs");
    const attempts = join(f.marks, "attempts");
    // Hold stat at its last live value until the second open. The first open
    // ends the real child only on the second rollback, never on a timer.
    writeFileSync(
      preload,
      `const fs = require('node:fs'), read = fs.readFileSync;
const proc = '/proc/${child.pid}', stat = read(proc+'/stat','utf8');
let opens = 0;
fs.readFileSync = (path,...args) => {
  if (path===proc+'/stat' && opens===1) return stat;
  if (path===proc+'/environ') {
    fs.appendFileSync(${JSON.stringify(attempts)},'x');
    if (++opens===1 && process.env.EXIT_NOW) process.kill(${child.pid},'SIGTERM');
    if (opens===1 || !process.env.EXIT_NOW)
      throw Object.assign(Error('denied environ'),{code:'EACCES'});
  }
  return read(path,...args);
};`,
    );
    const rollback = (exit: string) =>
      f.install({ NODE_OPTIONS: `--require=${preload}`, EXIT_NOW: exit }, ["--rollback", "--yes"]);
    const denied = rollback("");
    expect(denied.status).toBe(1);
    expect(denied.stderr).toContain(`cannot inspect TS daemon PID ${child.pid}`);
    expect(denied.stderr).toContain("(EACCES)");
    expect(f.state()).toEqual(before);
    writeFileSync(attempts, "");
    const done = rollback("yes");
    expect(done.status, done.stderr).toBe(0);
    expect(readFileSync(attempts, "utf8")).toBe("xx");
    expect(existsSync(f.current)).toBe(false);
    await child.release();
  },
);
