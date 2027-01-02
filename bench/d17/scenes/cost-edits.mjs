// Review of beta.269, part b: 20 edits by eight agents, each in a worktree of its own.
import { readFileSync } from "node:fs";
import { sleep } from "../../runners/side.mjs";
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
const F = 200;
export default {
  files: F,
  async run(s) {
    const { agent, side } = s;
    const { meter } = s.kit;
    await agent.squeal("run", "--all", "--wait", 600_000);
    const all = [agent];
    const began = meter.seconds();
    for (let n = 2; n <= 8; n++) all.push(await s.another(`tree${n}`));
    const rest = async (a) => (await s.until(async () => (await side.counts(a.cwd))?.passing === F, 240_000, 500)) !== null;
    for (const a of all) if (!(await rest(a))) s.note(`not at rest: ${a.cwd.split("/").at(-1)} ${JSON.stringify(await side.counts(a.cwd))}`);
    await sleep(10_000);
    s.row("processor seconds, seven more worktrees", meter.seconds() - began);
    const top = { all: 0, daemon: 0 };
    const timer = setInterval(() => {
      let sum = 0, daemons = 0;
      for (const pid of meter.pids()) {
        const kb = Number(/^RssAnon:\s+(\d+) kB/m.exec(text(`/proc/${pid}/status`))?.[1] ?? 0);
        sum += kb;
        if (/squeal\0.*(daemon|store)|dist\/daemon/s.test(text(`/proc/${pid}/cmdline`))) daemons += kb;
      }
      top.all = Math.max(top.all, sum);
      top.daemon = Math.max(top.daemon, daemons);
    }, 100);
    const cpu = meter.seconds(), from = Date.now();
    let right = 0;
    for (let n = 0; n < 20; n++) {
      const a = all[n % 8];
      const broken = n % 2 === 0;
      const i = 20 + n;
      await a.edit(...s.module(i, broken));
      const t = Date.now();
      const reply = await a.squeal("status", "--wait", 120_000, s.test(i));
      s.row("an edit until its answer, s", (Date.now() - t) / 1000);
      if (reply.code === (broken ? 1 : 0)) right++;
      else s.note(`edit ${n}: exit ${reply.code}, wanted ${broken ? 1 : 0}: ${reply.text.slice(0, 500)}`);
      await sleep(Math.max(0, 4000 - (Date.now() - t)));
    }
    await sleep(15_000);
    clearInterval(timer);
    s.row("right answers of 20", right);
    s.row("processor seconds of 20 edits", meter.seconds() - cpu);
    s.row("time of 20 edits with the rest, s", (Date.now() - from) / 1000);
    s.row("memory, highest of all processes, MiB", top.all / 1024);
    s.row("memory, highest of the daemons, MiB", top.daemon / 1024);
    const idle = meter.seconds();
    await sleep(60_000);
    s.row("processor seconds in a minute at rest, 8 worktrees", meter.seconds() - idle);
  },
};
