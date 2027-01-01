// Twelve agents in twelve worktrees edit every 20 s and do not wait for the answer of the last `status --wait`.
// Every fifth edit reaches 25 test files. Waits pile up, and take the processor from the tests. (032-1392)
// It tips over only on a slow machine (EPYC 7763), so look at the machine beside the numbers.
import { now, sleep } from "../../runners/side.mjs";

const AGENTS = 12;
const EDITS = 9;
const EVERY = 20_000;

export default {
  files: 300,
  write(s) {
    s.put("src/shared.js", "export const shared = 0;\n");
    for (let i = 0; i < 25; i++)
      s.put(
        s.test(i),
        `import { expect, test } from "vitest";\nimport { shared } from "../src/shared.js";\nimport { f } from "../src/m${i}.js";\ntest("t", () => expect(f(1) + shared).toBe(${i + 2}));\n`,
      );
  },
  async run(s) {
    await s.agent.squeal("run", "--all", "--wait", 600_000);
    const agents = [];
    for (let n = 0; n < AGENTS; n++) agents.push(await s.another(`w${n}`));
    await s.agent.work(5000);
    const waits = [];
    let open = 0;
    let most = 0;
    await Promise.all(
      agents.map(async (agent, n) => {
        await sleep((n * EVERY) / AGENTS);
        for (let e = 0; e < EDITS; e++) {
          const from = now();
          const [path, text] =
            e % 5 === 4
              ? ["src/shared.js", `export const shared = 0; // ${n} ${e}\n`]
              : s.module(30 + ((n * EDITS + e) % 250));
          await agent.edit(path, text);
          most = Math.max(most, ++open);
          waits.push(
            s.side
              .squeal(["status", "--wait", "120000", path], { cwd: agent.cwd, ms: 180_000 })
              .then(({ code, ms }) => {
                open--;
                return code === 0 ? ms / 1000 : null;
              }),
          );
          await sleep(Math.max(0, EVERY - (now() - from)));
        }
      }),
    );
    const took = (await Promise.all(waits)).sort((a, b) => (a ?? 1e9) - (b ?? 1e9));
    s.row("edits without a result after 120 s", took.filter((t) => t === null).length);
    s.row("edit until its result, median", took[took.length >> 1]);
    s.row("edit until its result, slowest tenth", took[Math.ceil(took.length * 0.9) - 1]);
    s.row("most waiting commands at once", most);
  },
};
