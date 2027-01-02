// A broken global setup is repaired while it starts once more, and one that writes its own import. (032-1415)
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export default {
  files: 12,
  ownPlant: false,
  write(s) {
    const at = (name) => JSON.stringify(join(s.side.env.HOME, name));
    writeFileSync(join(s.side.env.HOME, "mode"), "works");
    s.put("vitest.config.js", `export default { test: { include: ["test/**/*.test.js"], globalSetup: ["./global.js"] } };\n`);
    s.put("service.js", `export default "up";\n`);
    s.put(
      "global.js",
      `import fs from "node:fs";
import service from "./service.js";
export default async () => {
  fs.appendFileSync(${at("starts")}, "x\\n");
  const mode = fs.readFileSync(${at("mode")}, "utf8");
  if (service === "up") return;
  if (mode === "own") fs.writeFileSync("service.js", 'export default "down"; // ' + Date.now() + "\\n");
  await new Promise((done) => setTimeout(done, mode === "own" ? 300 : 3000));
  throw new Error("the service is down");
};
`,
    );
  },
  async run(s) {
    const { agent } = s;
    const log = join(s.side.env.HOME, "starts");
    const starts = () => (existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(Boolean).length : 0);
    const mode = (m) => writeFileSync(join(s.side.env.HOME, "mode"), m);
    const passing = async () => (await s.counts())?.passing ?? 0;
    const startsTo = (n, ms) => s.until(async () => starts() >= n, ms);
    const ready = async () => {
      if ((await s.until(async () => (await passing()) === 12, 20_000)) === null) await agent.squeal("run", "--all", "--wait", 60_000);
    };
    let n = 0;
    await agent.squeal("run", "--all", "--wait", 60_000);
    for (const [what, path, text] of [
      ["the service file", "service.js", `export default "up";\n`],
      ["the configuration", "vitest.config.js", `export default { test: { include: ["test/**/*.test.js"] } };\n`],
    ]) {
      const config = readFileSync(join(s.cwd, "vitest.config.js"), "utf8");
      let from = starts();
      await agent.edit("service.js", `export default "down"; // ${n++}\n`);
      await startsTo(from + 1, 15_000);
      await agent.work(6000);
      await agent.edit("service.js", `export default "down"; // ${n++}\n`);
      s.planted(`a second start, ${what}`, (await startsTo(from + 2, 15_000)) !== null);
      await agent.work(500);
      await agent.edit(path, text);
      s.row(`repair of ${what} during the second start: ms until all 12 pass`, await s.until(async () => (await passing()) === 12, 25_000));
      await agent.edit("service.js", `export default "up";\n`);
      await agent.edit("vitest.config.js", config);
      await ready();
    }
    mode("own");
    const from = starts();
    await agent.edit("service.js", `export default "down"; // ${n++}\n`);
    await agent.work(30_000);
    s.row("a setup that writes what it imports, 30 s: starts", starts() - from);
    s.note((await agent.squeal("status")).text);
  },
};
