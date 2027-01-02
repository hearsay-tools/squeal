// Ten edits that 20 tests read, in eight worktrees at once: when each answer is whole, and the processor time. (032-1422)
import { sleep } from "../../runners/side.mjs";
import { fill, looked, memory, quiet } from "./looks.mjs";

const READERS = 20;
export const scene = (more = {}) => ({
  files: 100,
  write(s) {
    more.write?.(s);
    fill(s, 1000, 6);
    s.put("src/wide.js", "export const wide = 0;\n");
    for (let i = 0; i < READERS; i++)
      s.put(
        s.test(i),
        `import { expect, test } from "vitest";\nimport "../src/wide.js";\nimport { f } from "../src/m${i}.js";\ntest("t", () => expect(f(1)).toBe(${i + 2}));\n`,
      );
  },
  async run(s) {
    const agents = [s.agent];
    const all = await s.agent.squeal("run", "--all", "--wait", 600_000);
    if (all.code !== 0) s.note(`the first run: exit ${all.code} ${all.text.slice(0, 600)}`);
    for (let n = 1; n < 8; n++) agents.push(await s.another(`w${n}`));
    await quiet(s);
    const before = more.calls?.(s);
    const used = s.kit.meter.seconds();
    await Promise.all(
      agents.map(async (agent, w) => {
        await sleep(w * 300);
        for (let n = 0; n < 10; n++) {
          // Other bytes in each worktree, so no result of one is right for another.
          await agent.edit("src/wide.js", `export const wide = ${100 * (w + 1) + n};\n`);
          const done = await agent.squeal("status", "--wait", 300_000, "src/wide.js");
          s.row("edit that 20 tests read, in eight worktrees: answer with all", done.code === 0 ? done.ms / 1000 : null);
          await sleep(1000);
        }
      }),
    );
    await sleep(5000);
    s.row("80 such edits: processor seconds", s.kit.meter.seconds() - used);
    if (before) for (const [kind, n] of more.calls(s)) s.row(`80 such edits: git ${kind}, calls`, n - (before.get(kind) ?? 0));
    s.row("memory of the daemon and its store, MiB", memory(s));
    looked(s);
  },
});
export default scene();
