// Review of beta.270, part b: a waiting hook ends at its own time, whatever happens beside it, and a failure that comes
// in between ends it once.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { now, sleep } from "../../runners/side.mjs";
const F = 220, TIME = 12_000;
export default {
  files: F,
  config: () => ({ runtimeFiles: [{ project: "", tests: ["test/m11.test.js"], paths: ["gen/11.json"], createdByRun: false }] }),
  write(s) {
    s.put(".gitignore", "node_modules\nout/t-*\n"); s.put("gen/11.json", "0"); s.put("out/keep", "");
    const head = (i) => `import { expect, test } from "vitest";\nimport fs from "node:fs";\nimport { f } from "../src/m${i}.js";\n`;
    s.put(s.test(11), `${head(11)}test("a", async () => { fs.writeFileSync("gen/11.json", String(process.hrtime.bigint())); await new Promise((r) => setTimeout(r, 1000)); expect(f(1)).toBe(13); });\n`);
    s.put(s.test(12), `${head(12)}test("a", async () => { fs.readdirSync("out"); await new Promise((r) => setTimeout(r, 1000)); expect(f(1)).toBe(14); });\n`);
    s.put(s.test(13), `${head(13)}test("a", async () => { if (f(0) !== 14) await new Promise((r) => setTimeout(r, 25000)); expect(f(1)).toBe(15); }, 60000);\n`);
  },
  async run(s) {
    const { agent, side } = s, { meter } = s.kit;
    await agent.squeal("run", "--all", "--wait", 300_000);
    const args = agent.hooks.Stop.flatMap((g) => g.hooks).find((c) => c.asyncRewake)?.args ?? Object.values(agent.hooks).flat().flatMap((g) => g.hooks).find((c) => c.asyncRewake).args;
    const wait = async (a, what, { word = null, beside = () => () => {} } = {}) => {
      side.env.SQUEAL_WAITER_TIMEOUT_MS = String(TIME);
      const input = JSON.stringify({ session_id: a.session, transcript_path: join(side.env.TMPDIR, `${a.session}.jsonl`), cwd: a.cwd, permission_mode: "default", hook_event_name: "Stop", stop_hook_active: false });
      const end = beside(), cpu = meter.seconds();
      const r = await a.command(args, input, 60_000);
      end();
      delete side.env.SQUEAL_WAITER_TIMEOUT_MS;
      s.row(`seconds until the hook ends, ${what}`, r.ms / 1000);
      s.row(`exit code, ${what}`, r.code);
      s.row(`processor seconds meanwhile, ${what}`, meter.seconds() - cpu);
      if (word) s.row(`told, ${what}`, r.text.includes(word));
      else s.row(`silent, ${what}`, r.text === "");
      if (r.text && !word) s.note(`${what}: ${r.text.slice(0, 600)}`);
    };
    // Each in a session and a worktree of its own, whose own hooks are not running: only the one that is measured waits.
    const one = async (name, i, broken, stop) => {
      const a = await s.another(name);
      await s.until(async () => (await side.counts(a.cwd))?.passing === F, 120_000, 500);
      side.env.SQUEAL_WAITER_TIMEOUT_MS = "300";
      await a.prompt();
      if (i !== null) await a.edit(...s.module(i, broken));
      if (stop) await a.stop();
      await sleep(600);
      return a;
    };
    const every = (ms, act) => () => { const t = setInterval(act, ms); return () => clearInterval(t); };
    await wait(await one("e1", null, false, true), "idle, nothing owed");
    await wait(await one("e2", 30, false, false), "in a turn");
    let a = await one("e3", 30, false, true);
    await wait(a, "idle after an edit");
    a = await one("e4", 11, false, true);
    await wait(a, "the test that writes its file, and a program writes it too", { beside: every(300, () => writeFileSync(join(a.cwd, "gen/11.json"), String(now()))) });
    a = await one("e5", 12, false, true);
    let n = 0;
    await wait(a, "a program writes in the folder that the test lists", { beside: every(50, () => { const d = join(a.cwd, `out/t-${n++ % 5}`); rmSync(d, { recursive: true, force: true }); mkdirSync(d); }) });
    a = await one("e6", 13, true, true);
    await wait(a, "a test of 25 s still runs");
    a = await one("e7", 30, false, true);
    let k = 0;
    await wait(a, "somebody edits what 220 tests read every 2 s", { beside: every(2000, () => writeFileSync(join(a.cwd, "src/core.js"), `export const core = (x) => x + 1; // ${k++}\n`)) });
    a = await one("e8", 31, false, true);
    await wait(a, "a failure comes after 4 s", { word: s.test(31), beside: () => { const t = setTimeout(() => writeFileSync(join(a.cwd, s.module(31, true)[0]), s.module(31, true)[1]), 4000); return () => clearTimeout(t); } });
  },
};
