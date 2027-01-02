// Review of beta.270, part b: a session is idle, and its edit left far tests without a result. Another worktree makes the
// same edit and runs all. When does the idle session learn of the failure, and how often?
import { now, sleep } from "../../runners/side.mjs";
const F = 300, FAR = 200;
const core = (n, far) => `export const core = (x) => x + (x === 7 ? ${far} : 1); // ${n}\n`;
export default {
  files: F,
  write(s) {
    s.put("src/core.js", core(0, 1));
    for (let i = 240; i < F; i++)
      s.put(s.test(i), `import { expect, test } from "vitest";\nimport { core } from "../src/core.js";\nimport { f } from "../src/m${i}.js";\ntest("a", () => { expect(core(1)).toBe(2); f(1); });\n`);
    s.put(s.test(FAR), `import { expect, test } from "vitest";\nimport { f } from "../src/m${FAR}.js";\ntest("a", () => expect(f(7)).toBe(${FAR + 8}));\n`);
  },
  async run(s) {
    const { agent, side } = s;
    await agent.squeal("run", "--all", "--wait", 600_000);
    const a = await s.another("a1"), b = await s.another("b1");
    for (const t of [a, b]) await s.until(async () => (await side.counts(t.cwd))?.passing === F, 180_000, 500);
    for (const [n, pause] of [[1, 15_000], [2, 30_000]]) {
      await a.prompt();
      await a.edit("src/core.js", core(n, 2));
      await a.stop();
      const resting = a.rest(pause + 85_000);
      await sleep(pause);
      const open = await side.counts(a.cwd);
      s.note(`round ${n}: ${JSON.stringify(open)}`);
      const early = a.messages.some((m) => m.text.includes(s.test(FAR)) && m.at > 0 && m.text.includes("FAIL") && m.round === undefined);
      s.row("files without a result when the other begins", F - open.current);
      s.row("told already", early && a.messages.filter((m) => m.round === undefined).some((m) => m.text.includes(s.test(FAR))));
      await b.prompt();
      const from = a.time(), t0 = Date.now();
      await b.edit("src/core.js", core(n, 2));
      const reply = await b.squeal("run", "--all", "--wait", 120_000);
      s.row("the other's answer is a fail", reply.code === 1);
      await b.stop();
      await resting;
      const stored = s.results(t0).get(s.test(FAR));
      const news = a.messages.filter((m) => m.at >= from && /FAIL/.test(m.text) && m.text.includes(s.test(FAR)));
      s.row("idle session told of the failure, times", news.length);
      s.row("failure stored until told, s", news.length && stored ? (news[0].at - from - stored) / 1000 : null);
      s.note(`round ${n}: ${JSON.stringify(a.messages.filter((m) => m.round === undefined)).slice(0, 2500)}`);
      for (const m of a.messages) m.round ??= n;
      const now2 = a.time();
      await a.prompt();
      await a.look();
      s.row("told with the next prompt", a.messages.some((m) => m.at >= now2 && m.text.includes(s.test(FAR))));
      for (const t of [a, b]) { await t.edit("src/core.js", core(n, 1)); await t.squeal("run", "--all", "--wait", 120_000); await t.stop(); }
      await sleep(5000);
      for (const m of a.messages) m.round ??= n;
    }
  },
};
