// Review of beta.270, part b: idle sessions in nine worktrees beside tests that write a declared file, copy a folder or
// make a name from the time, with more than 200 test files. Each failure and each repair once, and the cost at rest.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { now, sleep } from "../../runners/side.mjs";
const TREES = 8, F = 240;
const text = (p) => { try { return readFileSync(p, "utf8"); } catch { return ""; } };
const head = (i) => `import { expect, test } from "vitest";\nimport fs from "node:fs";\nimport { f } from "../src/m${i}.js";\n`;
const body = {
  11: `fs.writeFileSync("gen/11.json", String(process.hrtime.bigint())); await new Promise((r) => setTimeout(r, 1500));`,
  12: `fs.writeFileSync("gen/12.json", String(process.hrtime.bigint())); await new Promise((r) => setTimeout(r, 1500));`,
  13: `const d = "out/t-" + Date.now(); fs.mkdirSync(d); fs.cpSync("fixtures", d + "/c", { recursive: true }); fs.rmSync(d, { recursive: true }); await new Promise((r) => setTimeout(r, 1500));`,
  14: `const d = "out/t-" + Date.now(); fs.mkdirSync(d); fs.writeFileSync(d + "/f", "x"); await new Promise((r) => setTimeout(r, 1500));`,
};
export default {
  files: F,
  config: () => ({
    runtimeFiles: [11, 12].map((i) => ({ project: "", tests: [`test/m${i}.test.js`], paths: [`gen/${i}.json`], createdByRun: false })),
  }),
  write(s) {
    s.put(".gitignore", "node_modules\nout/t-*\n");
    s.put("fixtures/in/value", "1"); s.put("out/keep", ""); s.put("gen/11.json", "0"); s.put("gen/12.json", "0");
    for (const [i, b] of Object.entries(body))
      s.put(s.test(i), `${head(i)}test("a", async () => { ${b} expect(f(1)).toBe(${Number(i) + 2}); });\n`);
  },
  async run(s) {
    const { agent, side } = s, { meter } = s.kit;
    await agent.squeal("run", "--all", "--wait", 600_000);
    const all = [];
    for (let n = 0; n < TREES; n++) all.push(await s.another(`w${n}`));
    for (const a of all) await s.until(async () => (await side.counts(a.cwd))?.passing === F, 180_000, 500);
    const waiters = () => meter.pids().filter((p) => /waiter/.test(text(`/proc/${p}/cmdline`))).length;
    const runs = () => countRuns(s);
    const rest = async (what, ms = 45_000) => {
      const cpu = meter.seconds(), r = runs();
      await sleep(ms);
      s.row(`processor seconds a minute at rest, ${what}`, ((meter.seconds() - cpu) * 60_000) / ms);
      s.row(`runs begun at rest, ${what}`, runs() - r);
    };
    // Everybody did a little and ended its turn.
    await Promise.all(all.map(async (a, n) => { await a.prompt(); await a.edit(...s.module(30 + n)); await a.stop(); }));
    for (const a of all) await s.until(async () => (await side.counts(a.cwd))?.passing === F, 120_000, 500);
    await sleep(5000);
    s.row("waiting hooks, eight idle sessions", waiters());
    await rest("eight idle");
    // `act` ends with the turn ended. Then the news comes: how often, when, in which step.
    const told = async (what, list, paths, act, word, ms = 40_000) => {
      const from = list.map((a) => a.time());
      await Promise.all(list.map(act));
      const t = now();
      const stops = list.map((a) => a.time());
      await Promise.all(list.map((a) => a.rest(ms)));
      list.forEach((a, n) => {
        const news = a.messages.filter((m) => m.at >= from[n] && word.test(m.text) && m.text.includes(paths[n]));
        s.row(`times told, ${what}, ${paths[n]}`, news.length);
        s.row(`woken, ${what}, ${paths[n]}`, news.filter((m) => m.step === "wakes").length);
        s.row(`turn's end until told, ${what}, ${paths[n]}, s`, news.length ? (news[0].at - stops[n]) / 1000 : null);
        if (news.length !== 1) s.note(`${what} ${paths[n]}: ${JSON.stringify(a.messages.filter((m) => m.at >= from[n])).slice(0, 3000)}`);
      });
      return t;
    };
    const four = all.slice(0, 4), ids = [11, 12, 13, 14], names = ids.map((i) => s.test(i));
    const change = (broken) => async (a) => { const n = four.indexOf(a); await a.prompt(); await a.edit(...s.module(ids[n], broken)); await a.stop(); };
    await told("broken, turn ended", four, names, change(true), /FAIL/);
    await told("repaired, turn ended", four, names, change(false), /recovered|PASS/);
    // Steady edits of what 240 tests read, in four trees at a time of their own; the last one breaks.
    const core = (n, bad) => `export const core = (x) => x + ${bad ? 2 : 1}; // ${n}\n`;
    const steady = (bad) => async (a) => {
      await a.prompt();
      for (let n = 0; n < 6; n++) { await a.edit("src/core.js", core(`${bad} ${n}`, false)); await sleep(1500); }
      await a.edit(...s.module(ids[four.indexOf(a)], bad));
      await a.stop();
    };
    await told("broken after steady edits", four, names, steady(true), /FAIL/, 60_000);
    await told("repaired after steady edits", four, names, steady(false), /recovered|PASS/, 60_000);
    // The daemon ends and begins while the news is on its way.
    await told("broken, daemon begins again", four, names, async (a) => {
      await change(true)(a);
      if (a === four[0]) { await side.squeal(["stop"], { cwd: a.cwd }); }
      await sleep(700); await side.squeal(["start"], { cwd: a.cwd });
      await side.squeal(["start"], { cwd: all[four.indexOf(a) + 4].cwd });
    }, /FAIL/, 60_000);
    await told("repaired, daemon begins again", four, names, change(false), /recovered|PASS/);
    for (const a of all) {
      const whole = await s.until(async () => (await side.counts(a.cwd))?.passing === F, 180_000, 500);
      if (whole === null) s.note(`not whole: ${a.cwd.split("/").at(-1)} ${JSON.stringify(await side.counts(a.cwd))}`);
    }
    s.row("all eight trees whole again", (await Promise.all(all.map(async (a) => (await side.counts(a.cwd))?.passing === F))).every(Boolean));
    await sleep(5000);
    s.row("waiting hooks, after all that", waiters());
    await rest("after all that");
    // A program writes the declared files of two trees, as a run of the test outside Squeal does.
    const before = all.map((a) => a.messages.length);
    const timer = setInterval(() => { for (const a of all.slice(0, 2)) for (const i of [11, 12]) writeFileSync(join(a.cwd, `gen/${i}.json`), String(now())); }, 500);
    await rest("a program writes declared files");
    clearInterval(timer);
    s.row("idle sessions told of it", all.filter((a, n) => a.messages.length > before[n]).length);
    await Promise.all(all.map((a) => a.end()));
    s.row("waiting hooks end with their sessions, s", await s.until(() => waiters() === 0, 20_000, 100));
  },
};
import { DatabaseSync } from "node:sqlite";
function countRuns(s) {
  const db = new DatabaseSync(join(s.cwd, ".git/squeal/store.sqlite"), { readOnly: true });
  try { return db.prepare("select count(*) as n from runs").get().n; } finally { db.close(); }
}
