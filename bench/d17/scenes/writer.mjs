// A program writes eight times a second into an ignored folder that one test lists, and then it ends.
// When is every test file current again, when somebody asks for all and when nobody does? (032-1394)
// The D17 table's lane `writer` has the same project and the same program.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** The ignored folder and the test that lists it, as `[path, text]`. */
export const listing = (plan) => [
  [".gitignore", "node_modules\n.tmp\n"],
  ["scratch/keep", ""],
  [
    plan.testPath(0),
    `import { readdirSync } from "node:fs";\nimport { join } from "node:path";\nimport { expect, test } from "vitest";\nimport { f } from "../src/m0.js";\ntest("lists", () => {\n  readdirSync(join(import.meta.dirname, "../scratch"), { recursive: true });\n  expect(f(1)).toBe(2);\n});\n`,
  ],
];

/** Starts the program. Call what it returns to end it. */
export function program(root) {
  const folder = join(root, "scratch/.tmp");
  let n = 0;
  const timer = setInterval(() => {
    const at = join(folder, `p${n++ % 5}`);
    rmSync(at, { recursive: true, force: true });
    mkdirSync(at, { recursive: true });
    writeFileSync(join(at, "x.js"), String(n));
  }, 125);
  return () => clearInterval(timer);
}

export default {
  files: 200,
  write(s) {
    for (const [path, text] of listing(s.plan)) s.put(path, text);
  },
  async run(s) {
    const { agent } = s;
    await agent.squeal("run", "--all", "--wait", 300_000);
    const whole = async () => (await s.counts())?.passing === s.files;
    for (const asks of [true, false]) {
      const end = program(s.cwd);
      await agent.work(15_000);
      const before = s.kit.meter.seconds();
      await agent.work(15_000);
      s.row("processor seconds in 15 s of writing", s.kit.meter.seconds() - before);
      await agent.edit(...s.module(20 + Number(asks)));
      await agent.work(3000);
      end();
      const asked = asks
        ? s.side.squeal(["run", "--all", "--wait", "120000"], { cwd: s.cwd })
        : null;
      s.row(
        `all current after the last write, ${asks ? "somebody asks" : "nobody asks"}`,
        await s.until(whole),
      );
      const answer = await asked;
      if (answer && answer.code !== 0)
        s.note(`run --all --wait: exit ${answer.code} ${answer.text}`);
    }
  },
};
