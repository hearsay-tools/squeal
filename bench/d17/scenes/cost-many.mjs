// Review of the recorder 11: 100 tests that each copy the same folder of 1,000 files, as the tests of a command line tool do.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "../../runners/side.mjs";
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
const body = (i) => `import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { expect, test } from "vitest";
import { f } from "../src/m${i}.js";
test("copies", () => {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), "x-"));
  fs.cpSync("template", d + "/c", { recursive: true });
  const names = fs.readdirSync(d + "/c", { recursive: true }).length;
  fs.rmSync(d, { recursive: true });
  expect(names).toBeGreaterThan(1000);
  expect(f(1)).toBe(${i + 2});
});
`;
export default {
  files: 120,
  write(s) {
    for (let k = 0; k < 1000; k++) s.put(`template/d${k % 50}/f${k}`, `${k} `.padEnd(200, "x"));
    for (let i = 20; i < 120; i++) s.put(s.test(i), body(i));
  },
  async run(s) {
    const { agent, side } = s;
    const { meter } = s.kit;
    const all = async (cwd) => (await side.counts(cwd))?.passing === s.files;
    const memory = () => meter.pids().reduce((sum, pid) => sum + Number(/^RssAnon:\s+(\d+) kB/m.exec(text(`/proc/${pid}/status`))?.[1] ?? 0), 0) / 1024;
    let top = 0;
    const timer = setInterval(() => { top = Math.max(top, memory()); }, 100);
    // Until every result is there, and the processor time until 4 s after that.
    const whole = async (name, cwd, doing) => {
      const cpu = meter.seconds(), from = Date.now();
      await doing();
      s.row(`all current, s: ${name}`, (await s.until(() => all(cwd), 240_000)) === null ? null : (Date.now() - from) / 1000);
      await sleep(4000);
      s.row(`processor seconds: ${name}`, meter.seconds() - cpu);
    };
    await whole("the first run", s.cwd, () => agent.squeal("run", "--all", "--wait", 600_000));
    for (let round = 0; round < 3; round++) {
      const cpu = meter.seconds(), from = Date.now();
      await agent.edit(...s.module(3));
      await agent.squeal("status", "--wait", 120_000, s.test(3));
      s.row("until the answer, s: edit of a module of a plain test", (Date.now() - from) / 1000);
      await sleep(4000);
      s.row("processor seconds: edit of a module of a plain test", meter.seconds() - cpu);
    }
    const since = Date.now(), cpu = meter.seconds();
    await agent.edit("template/d7/f7", `${Date.now()}`.padEnd(200, "y"));
    await sleep(500);
    await agent.squeal("run", "--all", "--wait", 300_000);
    s.row("s: edit of a file that 100 tests copy, all answered", (Date.now() - since) / 1000);
    await sleep(4000);
    s.row("processor seconds: edit of a file that 100 tests copy", meter.seconds() - cpu);
    s.row("tests that ran for it", s.results(since).size);
    s.row("memory at rest, MiB", memory());
    await side.squeal(["stop"], { cwd: s.cwd });
    await sleep(1000);
    await whole("a start, nothing changed", s.cwd, () => side.squeal(["start"], { cwd: s.cwd }));
    let two;
    await whole("another worktree", join(s.cwd, "../tree2"), async () => { two = await s.another("tree2"); });
    s.row("memory at rest with two worktrees, MiB", memory());
    clearInterval(timer);
    s.row("memory, highest, MiB", top);
    s.row("the store, MiB", statSync(join(s.cwd, ".git/squeal/store.sqlite")).size / 2 ** 20);
  },
};
