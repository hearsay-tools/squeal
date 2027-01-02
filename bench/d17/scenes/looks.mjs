// What a look at all files costs: ten edits that 20 tests read, a prompt and a turn end without news, the first ones
// after a rest, after a branch switch and after a new file. In a large tree: 24,000 more files in 4,000 folders. (032-1422)
import { now, sleep } from "../../runners/side.mjs";

const READERS = 20;
export const fill = (s, folders, each) => {
  for (let k = 0; k < folders; k++)
    for (let n = 0; n < each; n++) s.put(`data/a${k % 40}/b${k}/c${n}.txt`, `${k} ${n}\n`);
};
export const timed = async (s, name, act) => {
  const from = now();
  const said = await act();
  s.row(name, now() - from);
  return said;
};
/** Until Squeal uses no processor for 5 s. */
export async function quiet(s, most = 120_000) {
  const end = now() + most;
  let last = s.kit.meter.seconds();
  for (let still = 0; still < 5 && now() < end; ) {
    await sleep(1000);
    const used = s.kit.meter.seconds();
    still = used - last < 0.1 ? still + 1 : 0;
    last = used;
  }
}
const both = async (s, when) => {
  await timed(s, `prompt ${when}, ms`, () => s.agent.prompt());
  await sleep(300);
  await timed(s, `turn end ${when}, ms`, () => s.agent.stop());
};

export default {
  files: 600,
  write(s) {
    fill(s, 4000, 6);
    s.put("src/wide.js", "export const wide = 0;\n");
    for (let i = 0; i < READERS; i++)
      s.put(
        s.test(i),
        `import { expect, test } from "vitest";\nimport "../src/wide.js";\nimport { f } from "../src/m${i}.js";\ntest("t", () => expect(f(1)).toBe(${i + 2}));\n`,
      );
  },
  async run(s) {
    const { agent } = s;
    const git = async (...args) => {
      const reply = await s.side.run("git", args, { cwd: s.cwd });
      if (reply.code !== 0) throw new Error(`git ${args[0]}: ${reply.text}`);
    };
    const all = await agent.squeal("run", "--all", "--wait", 600_000);
    if (all.code !== 0) s.note(`the first run: exit ${all.code} ${all.text.slice(0, 600)}`);
    await quiet(s);
    const used = s.kit.meter.seconds();
    for (let n = 0; n < 10; n++) {
      await agent.edit("src/wide.js", `export const wide = ${n + 1};\n`);
      const done = await agent.squeal("status", "--wait", 300_000, "src/wide.js");
      s.row("edit that 20 tests read: answer with all", done.code === 0 ? done.ms / 1000 : null);
      await sleep(1000);
    }
    await sleep(5000);
    s.row("ten such edits: processor seconds", s.kit.meter.seconds() - used);
    await quiet(s);
    const before = s.kit.meter.seconds();
    for (let n = 0; n < 15; n++) {
      await both(s, "without news");
      await sleep(300);
    }
    s.row("15 prompts and turn ends: processor seconds", s.kit.meter.seconds() - before);
    for (let n = 0; n < 2; n++) {
      await agent.rest(45_000);
      await both(s, "after a rest");
    }
    for (let n = 0; n < 3; n++) {
      await quiet(s, 30_000);
      await git("checkout", "-q", "-b", `side${n}`);
      for (let k = 0; k < 20; k++) s.put(`data/a1/b1/new${n}-${k}.txt`, `${k}\n`);
      await git("add", "-A");
      await git("commit", "-qm", `side ${n}`);
      await both(s, "after a commit on a new branch");
      await quiet(s, 30_000);
      await git("checkout", "-q", "-");
      await both(s, "after a switch back");
    }
    for (let n = 0; n < 5; n++) {
      await quiet(s, 20_000);
      s.put(`data/a2/b2/more${n}.txt`, "x\n");
      await sleep(500);
      await both(s, "after a new file");
    }
  },
};
