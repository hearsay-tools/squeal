// A global setup that stays broken. How often is it started? (032-1415)
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export default {
  files: 20,
  ownPlant: false,
  write(s) {
    const home = s.side.env.HOME;
    const mode = JSON.stringify(join(home, "mode.json"));
    const said = JSON.stringify(join(home, "starts"));
    writeFileSync(join(home, "mode.json"), JSON.stringify({ fail: true, ms: 200 }));
    writeFileSync(join(home, "starts"), "");
    s.put("vitest.config.js", `export default { test: { include: ["test/**/*.test.js"], globalSetup: ["./global.js"] } };\n`);
    s.put("log.txt", "0\n");
    s.put(
      "global.js",
      `import fs from "node:fs";
export default async () => {
  const mode = JSON.parse(fs.readFileSync(${mode}, "utf8"));
  fs.appendFileSync(${said}, Date.now() + " " + process.pid + "\\n");
  if (mode.write) fs.writeFileSync("log.txt", String(Date.now()) + "\\n");
  await new Promise((done) => setTimeout(done, mode.ms));
  if (mode.fail) throw new Error("the database is away");
};
`,
    );
  },
  async run(s) {
    const { agent } = s;
    const home = s.side.env.HOME;
    const starts = () => readFileSync(join(home, "starts"), "utf8").split("\n").filter(Boolean).length;
    const mode = (m) => writeFileSync(join(home, "mode.json"), JSON.stringify(m));
    const passing = async () => (await s.counts())?.passing ?? 0;
    const during = async (what, act) => {
      const before = starts();
      await act();
      s.row(`starts: ${what}`, starts() - before);
    };
    await during("one edit that reaches all 20 files, then 20 s", async () => {
      await agent.edit("src/core.js", "export const core = (x) => 1 + x;\n");
      await agent.work(20_000);
    });
    await during("130 s more without an edit", () => agent.work(130_000));
    await during("20 edits that reach nothing, one every 2 s", async () => {
      for (let i = 0; i < 20; i++) {
        await agent.edit(`other${i}.js`, `export default ${i};\n`);
        await agent.work(2000);
      }
      await agent.work(5000);
    });
    mode({ fail: true, ms: 200, write: true });
    await during("the setup writes a tracked file, one edit, then 20 s", async () => {
      await agent.edit("more1.js", "export default 1;\n");
      await agent.work(20_000);
    });
    mode({ fail: true, ms: 2000, write: true });
    await during("the same with 2 s until it fails, one edit, then 20 s", async () => {
      await agent.edit("more2.js", "export default 1;\n");
      await agent.work(20_000);
    });
    mode({ fail: true, ms: 8000 });
    await during("8 s until it fails, an edit of one test meanwhile, then 20 s", async () => {
      await agent.edit("src/core.js", "export const core = (x) => x + 1; // a\n");
      await agent.work(4000);
      await agent.edit("more3.js", "export default 1;\n");
      await agent.work(20_000);
    });
    mode({ fail: true, ms: 20_000 });
    await during("20 s until it fails, 6 edits in the first 12 s, then 60 s", async () => {
      for (let i = 0; i < 6; i++) {
        await agent.edit("burst.js", `export default ${i};\n`);
        await agent.work(2000);
      }
      await agent.work(60_000);
    });
    mode({ fail: false, ms: 200 });
    s.row("passing before an edit, the setup works", await passing());
    await agent.squeal("status", "--wait", 60_000, s.test(3));
    await agent.work(20_000);
    s.row("passing 20 s after somebody asked for one file", await passing());
    await agent.edit("more4.js", "export default 1;\n");
    s.row("edit that reaches nothing, until all 20 pass", await s.until(async () => (await passing()) === 20, 30_000));
    mode({ fail: true, ms: 200 });
    await agent.edit("src/core.js", "export const core = (x) => 1 + x; // b\n");
    await agent.work(8000);
    await during("the daemon stops and starts, then 20 s", async () => {
      await agent.squeal("stop");
      await agent.squeal("start");
      await agent.work(20_000);
    });
    mode({ fail: false, ms: 200 });
    await agent.edit("more5.js", "export default 1;\n");
    s.row("after the restart: edit that reaches nothing, until all 20 pass", await s.until(async () => (await passing()) === 20, 30_000));
    s.note((await agent.squeal("status")).text);
  },
};
