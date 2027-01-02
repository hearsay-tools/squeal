// Review of beta.269, part b: ten daemon starts in a project with 1,000 test files. Processor time of all processes, and RssAnon.
import { readFileSync } from "node:fs";
import { sleep } from "../../runners/side.mjs";
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
function memory(meter) {
  let all = 0, daemon = 0;
  for (const pid of meter.pids()) {
    const kb = Number(/^RssAnon:\s+(\d+) kB/m.exec(text(`/proc/${pid}/status`))?.[1] ?? 0);
    all += kb;
    if (/squeal\0.*(daemon|store)|dist\/daemon/s.test(text(`/proc/${pid}/cmdline`))) daemon = Math.max(daemon, kb);
  }
  return { all, daemon };
}
export default {
  files: 1000,
  async run(s) {
    const { agent, side } = s;
    const { meter } = s.kit;
    const run = (...a) => side.squeal(a.map(String), { cwd: s.cwd, ms: 900_000 });
    const filled = await run("run", "--all", "--wait", 840_000);
    s.note(`filled: exit ${filled.code} ${JSON.stringify(await s.counts())}`);
    s.row("every file has its result", (await s.until(async () => (await s.counts())?.passing === 1000, 300_000)) !== null);
    await sleep(8000);
    for (let n = 0; n < 10; n++) {
      const changed = n % 2 === 1;
      const kind = changed ? "one module changed while stopped" : "nothing changed";
      await run("stop");
      await sleep(800);
      if (changed) s.put(...s.module(10 + n));
      const top = { all: 0, daemon: 0 };
      const timer = setInterval(() => {
        const m = memory(meter);
        top.all = Math.max(top.all, m.all);
        top.daemon = Math.max(top.daemon, m.daemon);
      }, 100);
      const cpu = meter.seconds(), from = Date.now();
      await run("start");
      s.row(`start command, ${kind}, s`, (Date.now() - from) / 1000);
      const path = s.test(10 + n);
      const reply = await run("status", "--wait", 120_000, path);
      s.row(`first answer for one test, ${kind}, s`, (Date.now() - from) / 1000);
      s.row(`that answer is a pass, ${kind}`, reply.code === 0);
      const whole = await s.until(async () => (await s.counts())?.passing === 1000, 120_000, 500);
      s.row(`all 1,000 current again, ${kind}, s`, whole === null ? null : (Date.now() - from) / 1000);
      await sleep(Math.max(3000, 16_000 - (Date.now() - from)));
      clearInterval(timer);
      s.row(`processor seconds of one start, ${kind}`, meter.seconds() - cpu);
      s.row(`memory, highest of all processes, ${kind}, MiB`, top.all / 1024);
      s.row(`memory, highest of the daemon, ${kind}, MiB`, top.daemon / 1024);
    }
  },
};
