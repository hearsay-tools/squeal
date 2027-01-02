// A global setup fails for a reason outside the worktree. Who asks then, and what do they get? (032-1415)
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export default {
  files: 12,
  ownPlant: false,
  write(s) {
    const home = s.side.env.HOME;
    const at = (name) => JSON.stringify(join(home, name));
    writeFileSync(join(home, "offline"), "");
    s.put("vitest.config.js", `export default { test: { include: ["test/**/*.test.js"], globalSetup: ["./global.js"] } };\n`);
    s.put("service.txt", "up\n");
    s.put(
      "global.js",
      `import fs from "node:fs";
export default async () => {
  fs.appendFileSync(${at("starts")}, Date.now() + "\\n");
  const up = () => fs.readFileSync("service.txt", "utf8") === "up\\n";
  const was = up();
  if (!was) await new Promise((done) => setTimeout(done, 4000));
  if (!was || fs.existsSync(${at("offline")})) throw new Error("the database is away");
};
`,
    );
  },
  async run(s) {
    const { agent } = s;
    const offline = join(s.side.env.HOME, "offline");
    const log = join(s.side.env.HOME, "starts");
    const starts = () => (existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(Boolean).length : 0);
    const passing = async () => (await s.counts())?.passing ?? 0;
    const startsTo = async (n, ms) => s.until(async () => starts() >= n, ms);
    const ask = async (what, args) => {
      console.log("before", what, starts());
      setTimeout(async () => { const r = await s.side.squeal(["status", "--json"], { cwd: s.cwd }); const j = JSON.parse(r.text.slice(r.text.indexOf("{"))); console.log("2 s in", JSON.stringify(j.testFilesByPhase)); if (what.includes("status --wait <test>, still")) { console.log((await s.side.squeal(["status", "--full"], { cwd: s.cwd })).text); console.log((await s.side.squeal(["ps"], { cwd: s.cwd })).text); } }, 2000);
      const before = starts();
      const from = Date.now();
      const did = await agent.squeal(...args);
      const ms = Date.now() - from;
      await agent.work(3000);
      s.row(`${what}: exit code`, did.code);
      s.row(`${what}: ms`, ms);
      s.row(`${what}: starts`, starts() - before);
    };
    let n = 0;
    const fails = async () => {
      await agent.squeal("stop");
      writeFileSync(offline, "");
      await agent.squeal("start");
      await agent.edit("src/core.js", `export const core = (x) => 1 + x; // ${n++}\n`);
      for (let i = 0; i < 8; i++) { await agent.work(1000); console.log("starts", starts()); }
    };
    for (const [name, args] of [
      ["run --all", ["run", "--all", "--wait", 7000]],
      ["status --wait <test>", ["status", "--wait", 7000, s.test(3)]],
    ]) {
      await fails();
      await ask(`${name}, still away`, args);
      rmSync(offline);
      await ask(`${name}, back again`, args);
      s.row(`${name}, back again: passing of 12`, await passing());
    }
    // All pass now. A forced run that does not start takes none of them away.
    await agent.squeal("run", "--all", "--wait", 60_000);
    await agent.squeal("stop");
    writeFileSync(offline, "");
    await agent.squeal("start");
    await agent.squeal("run", "--all", "--force", "--wait", 7000);
    await ask("status --wait <test> after a forced run that failed", ["status", "--wait", 8000, s.test(3)]);
    rmSync(offline);
    await agent.squeal("run", "--all", "--force", "--wait", 30_000);
    // The repair comes during the second start.
    await agent.squeal("stop");
    await agent.squeal("start");
    let before = starts();
    await agent.edit("service.txt", "down\n");
    await agent.edit("src/core.js", `export const core = (x) => 1 + x; // ${n++}\n`);
    await startsTo(before + 1, 15_000);
    await agent.work(1500);
    await agent.edit("other.js", "export default 1;\n");
    s.row("repair in the second start: until that start, s", await startsTo(before + 2, 15_000));
    await agent.work(1000);
    await agent.edit("service.txt", "up\n");
    await agent.work(15_000);
    s.row("repair in the second start: starts", starts() - before);
    s.row("repair in the second start: passing of 12", await passing());
    s.note((await agent.squeal("status")).text);
  },
};
