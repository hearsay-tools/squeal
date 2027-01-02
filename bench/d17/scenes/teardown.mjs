// A global setup that only one process at a time can have, as a database on a fixed port, and a teardown of 1.5 s.
// Two batches one after the other, and an edit that cuts the first batch. (032-1407)
import { join } from "node:path";

export default {
  files: 8,
  config: (s) => ({
    checks: [
      {
        name: "suite",
        at: "edit",
        runner: "vitest",
        tests: Array.from({ length: 8 }, (_, i) => s.test(i)),
      },
    ],
  }),
  write(s) {
    const lock = JSON.stringify(join(s.side.env.HOME, "port.lock"));
    s.put(
      "vitest.config.js",
      `export default { test: { include: ["test/**/*.test.js"], setupFiles: ["./setup.js"], globalSetup: ["./global.js"] } };\n`,
    );
    s.put(
      "global.js",
      `import fs from "node:fs";\nexport default () => {\n  fs.writeFileSync(${lock}, "", { flag: "wx" });\n  return async () => {\n    await new Promise((done) => setTimeout(done, 1500));\n    fs.unlinkSync(${lock});\n  };\n};\n`,
    );
    s.put("setup.js", "await new Promise((done) => setTimeout(done, 1500));\n");
  },
  async run(s) {
    const { agent } = s;
    const current = async () => (await s.counts())?.passing === 8;
    const batches = await agent.squeal("run", "suite", "--wait", 60_000);
    s.row("two batches: exit code", batches.code);
    s.row("two batches: all 8 pass", await current());
    await agent.edit("src/core.js", "export const core = (x) => 1 + x;\n");
    await s.until(
      async () => (await s.side.status(s.cwd)).json?.testFilesByPhase?.running > 0,
      20_000,
    );
    await agent.work(1000);
    await agent.edit("src/core.js", "export const core = (x) => 1 + x; // again\n");
    s.row("an edit cuts the first batch: seconds until all 8 pass", await s.until(current, 60_000));
  },
};
