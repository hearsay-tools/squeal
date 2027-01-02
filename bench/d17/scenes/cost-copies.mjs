// Review of the recorder 11: what a test that copies a folder of 50, 1,000 or 10,000 files costs, until the answer and in processor time.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { sleep } from "../../runners/side.mjs";
const SIZES = [50, 1000, 10_000];
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
const body = (i, n) => `import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { expect, test } from "vitest";
import { f } from "../src/m${i}.js";
test("copies", () => {
  const d = fs.mkdtempSync(path.join(os.tmpdir(), "x-"));
  fs.cpSync("data${n}", d + "/c", { recursive: true });
  const names = fs.readdirSync(d + "/c", { recursive: true }).length;
  fs.rmSync(d, { recursive: true });
  expect(names).toBeGreaterThan(${n});
  expect(f(1)).toBe(${i + 2});
});
`;
export default {
  files: 20,
  write(s) {
    SIZES.forEach((n, at) => {
      for (let k = 0; k < n; k++) s.put(`data${n}/d${k % 50}/f${k}`, `${k} `.padEnd(200, "x"));
      s.put(s.test(10 + at), body(10 + at, n));
    });
  },
  async run(s) {
    const { agent, side } = s;
    const { meter } = s.kit;
    const all = async (cwd) => (await side.counts(cwd))?.passing === s.files;
    const store = () => statSync(join(s.cwd, ".git/squeal/store.sqlite")).size / 2 ** 20;
    // The answer, and the processor time until 4 s after it.
    const timed = async (name, path, doing) => {
      const cpu = meter.seconds(), since = Date.now();
      await doing();
      const from = Date.now();
      const reply = await agent.squeal("status", "--wait", 120_000, path);
      s.row(`until the answer, s: ${name}`, (Date.now() - from) / 1000);
      await sleep(4000);
      s.row(`processor seconds: ${name}`, meter.seconds() - cpu);
      if (reply.code !== 0) s.note(`${name}: exit ${reply.code} ${reply.text.slice(0, 300)}`);
      return s.results(since).has(path);
    };
    const top = { all: 0 };
    const timer = setInterval(() => {
      let sum = 0;
      for (const pid of meter.pids()) sum += Number(/^RssAnon:\s+(\d+) kB/m.exec(text(`/proc/${pid}/status`))?.[1] ?? 0);
      top.all = Math.max(top.all, sum);
    }, 100);
    const began = meter.seconds();
    await agent.squeal("run", "--all", "--wait", 600_000);
    s.row("every file has its result", (await s.until(() => all(s.cwd), 300_000)) !== null);
    await sleep(5000);
    s.row("processor seconds: the first run of all", meter.seconds() - began);
    for (let round = 0; round < 3; round++) {
      for (const [at, n] of SIZES.entries()) {
        await timed(`edit of a module, ${n} files copied`, s.test(10 + at), () => agent.edit(...s.module(10 + at)));
        const ran = await timed(`edit of a copied file, ${n} files copied`, s.test(10 + at), () =>
          agent.edit(`data${n}/d7/f7`, `${round} ${Date.now()}`.padEnd(200, "y")));
        s.row(`edit of a copied file runs the test, ${n} files copied`, ran);
      }
      await timed("edit of a module of a plain test", s.test(3), () => agent.edit(...s.module(3)));
    }
    s.row("memory, highest of all processes, MiB", top.all / 1024);
    for (let round = 0; round < 3; round++) {
      await side.squeal(["stop"], { cwd: s.cwd });
      await sleep(1000);
      await timed("start, nothing changed, the test with 10,000", s.test(12), () => side.squeal(["start"], { cwd: s.cwd }));
      s.row("all current after the start", (await s.until(() => all(s.cwd), 120_000)) !== null);
    }
    clearInterval(timer);
    const cpu = meter.seconds(), from = Date.now();
    const two = await s.another("two");
    s.row("another worktree, all current, s", (await s.until(() => all(two.cwd), 240_000)) === null ? null : (Date.now() - from) / 1000);
    await sleep(4000);
    s.row("processor seconds: another worktree", meter.seconds() - cpu);
    const idle = meter.seconds();
    await sleep(30_000);
    s.row("processor seconds in 30 s at rest", meter.seconds() - idle);
    s.row("the store, MiB", store());
  },
};
