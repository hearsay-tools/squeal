// Two Vitest projects whose global setups fail and write a tracked file. How often does each of them start? (032-1415)
import { appendFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SHARED = { fail: true, ms: 500, write: "tracked.log" };

export default {
  files: 12,
  ownPlant: true,
  config: () => ({ runner: { tierSize: 1 }, baseline: { onStart: "lookup-then-run-missing" }, coverage: { enabled: false } }),
  write(s) {
    const home = s.side.env.HOME;
    const at = (name) => JSON.stringify(join(home, name));
    writeFileSync(join(home, "mode.json"), JSON.stringify(SHARED));
    writeFileSync(join(home, "starts"), "");
    const part = (name, from) => {
      const include = [0, 1, 2, 3, 4, 5].map((i) => s.test(from + i));
      s.put(
        `${name}.setup.js`,
        `import fs from "node:fs";
import { spawn } from "node:child_process";
export default async () => {
  const mode = JSON.parse(fs.readFileSync(${at("mode.json")}, "utf8"));
  if (mode.only && mode.only !== "${name}") return;
  fs.appendFileSync(${at("starts")}, "${name} " + process.cwd() + "\\n");
  const own = mode.write?.replace("PROJECT", "${name}");
  if (own?.endsWith(".js")) fs.writeFileSync(own, "export const made = " + Date.now() + ";\\n");
  else if (own) fs.appendFileSync(own, "${name}\\n");
  if (mode.left) spawn("sh", ["-c", "sleep 2; echo left >> tracked.log"], { detached: true, stdio: "ignore" }).unref();
  await new Promise((done) => setTimeout(done, mode.ms));
  if (mode.fail) throw new Error("the database is away");
};
`,
      );
      return `{ test: { name: "${name}", include: ${JSON.stringify(include)}, globalSetup: ["./${name}.setup.js"] } }`;
    };
    const projects = `${part("left", 0)}, ${part("right", 6)}`;
    s.put("vitest.config.js", `export default { test: { projects: [${projects}] } };\n`);
    for (const name of ["tracked.log", "left.log", "right.log"]) s.put(name, "");
    s.put("src/made.js", "export const made = 0;\n");
    appendFileSync(join(s.cwd, s.test(0)), `\nimport "${"../".repeat(s.test(0).split("/").length - 1)}src/made.js";\n`);
  },
  async run(s) {
    const { agent } = s;
    const home = s.side.env.HOME;
    const lines = () => readFileSync(join(home, "starts"), "utf8").split("\n").filter(Boolean);
    const mode = (m) => writeFileSync(join(home, "mode.json"), JSON.stringify(m));
    const passing = async () => (await s.counts())?.passing ?? 0;
    let n = 0;
    const other = (who = agent) => who.edit("other.js", `export default ${n++};\n`);
    const said = (what, from) => {
      const since = lines().slice(from).map((l) => l.split(" ")[0]);
      for (const name of ["left", "right"]) s.row(`${what}: ${name}`, since.filter((l) => l === name).length);
    };
    const healthy = async (what) => {
      mode({ fail: false, ms: 200 });
      await other();
      const took = await s.until(async () => (await passing()) === 12, 30_000);
      if (what) s.row(what, took);
      if (took === null) await agent.squeal("run", "--all", "--wait", 60_000);
    };
    await agent.work(60_000);
    s.planted("a setup started and failed", lines().length > 0);
    said("first start, one log, 60 s", 0);
    let from = lines().length;
    await other();
    await agent.work(20_000);
    said("one edit, one log, 20 s", from);
    mode({ ...SHARED, write: "PROJECT.log" });
    from = lines().length;
    await other();
    await agent.work(20_000);
    said("one edit, a log each, 20 s", from);
    await healthy("the service is back and an edit, until all 12 pass");

    mode(SHARED);
    from = lines().length;
    const config = readFileSync(join(s.cwd, "vitest.config.js"), "utf8");
    await agent.edit("vitest.config.js", `${config}// both break\n`);
    await agent.work(60_000);
    said("both worked and break, 60 s", from);

    mode({ fail: true, ms: 4000 });
    from = lines().length;
    await other();
    await s.until(async () => lines().length > from, 15_000);
    await agent.work(1000);
    mode({ fail: false, ms: 200 });
    await other();
    await agent.work(20_000);
    s.row("repaired by an edit during the first start: passing of 12 after 20 s", await passing());
    await healthy();

    for (const [what, m] of [
      ["only left is broken, 20 s", { ...SHARED, only: "left" }],
      ["only left, a process it left writes 2 s later, 20 s", { fail: true, ms: 300, left: true, only: "left" }],
      ["only left, it writes a module that a test imports, 20 s", { fail: true, ms: 300, write: "src/made.js", only: "left" }],
    ]) {
      mode(m);
      from = lines().length;
      await agent.edit("src/core.js", `export const core = (x) => 1 + x; // ${n++}\n`);
      await agent.work(20_000);
      said(what, from);
      mode({ fail: false, ms: 200 });
      await agent.work(3000);
      await healthy();
    }

    mode(SHARED);
    const second = await s.another("second");
    await second.work(20_000);
    await agent.edit("src/core.js", `export const core = (x) => 1 + x; // ${n++}\n`);
    await agent.work(20_000);
    from = lines().length;
    await other();
    await agent.work(20_000);
    const since = lines().slice(from);
    s.row("two worktrees, an edit in the first: starts there", since.filter((l) => l.endsWith(s.cwd)).length);
    s.row("two worktrees, an edit in the first: starts in the second", since.filter((l) => l.endsWith("/second")).length);
    s.note((await agent.squeal("status")).text);
  },
};
