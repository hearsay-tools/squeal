// A global setup that fails until 5 s after its first failure, as a port that another program still holds.
// What gets its result by itself, and which edit brings the rest? No test has an earlier result. (032-1407, 032-1415)
import { join } from "node:path";

export default {
  files: 8,
  write(s) {
    const first = JSON.stringify(join(s.side.env.HOME, "first-failure"));
    s.put(
      "vitest.config.js",
      `export default { test: { include: ["test/**/*.test.js"], globalSetup: ["./global.js"] } };\n`,
    );
    s.put(
      "global.js",
      `import fs from "node:fs";\nexport default () => {\n  if (!fs.existsSync(${first})) fs.writeFileSync(${first}, String(Date.now()));\n  if (Date.now() - Number(fs.readFileSync(${first}, "utf8")) < 5000)\n    throw new Error("listen EADDRINUSE: address already in use 127.0.0.1:5433");\n};\n`,
    );
  },
  async run(s) {
    const { agent } = s;
    const passing = async () => (await s.counts())?.passing ?? 0;
    await agent.edit("src/core.js", "export const core = (x) => 1 + x;\n");
    const told = await agent.work(60_000, { until: (text) => text.includes("EADDRINUSE") });
    s.planted("the setup failed", told !== null);
    await agent.work(150_000);
    s.row("files of 8 that pass by themselves after 150 s", await passing());
    await agent.edit("other.js", "export default 1;\n");
    s.row(
      "edit of a file that no test reads, until all 8 pass",
      await s.until(async () => (await passing()) === 8, 25_000),
    );
    const since = Date.now();
    await agent.edit("src/core.js", "export const core = (x) => x + 1; // again\n");
    s.row(
      "edit of a file that all tests read, until all 8 ran",
      await s.until(() => s.results(since).size === 8, 60_000),
    );
  },
};
