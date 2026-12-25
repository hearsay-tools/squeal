import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { covering } from "./coverage-helpers.js";
import { openFixture, outcomes, readsTest, ref, SLOW } from "./helpers.js";

/*
 * 032-613: a package that is a link to a folder outside the worktree. Vite
 * keeps what it loaded from there for a listing. A save right after that is in
 * the key of the next run, so that run must not use what Vite kept.
 */

const modules = resolve(import.meta.dirname, "../../../node_modules");
const which = (text: string) => `export const which = "${text}";\n`;
const mod = ref("test/dep.test.ts");

/** Copies `source.js` of the package over its `built.js`, from a file that finds it at `to`. */
const build = (to: string) =>
  `const at = (name) => new URL("${to}" + name, import.meta.url);\n` +
  'const build = () => copyFileSync(at("source.js"), at("built.js"));\n';
const COPY = 'import { copyFileSync } from "node:fs";\n';

/** A worktree with this Vitest and a link to a package `dep`, which exports `which`. */
async function linked(vitest: string, files: Record<string, string>, more = {}) {
  const dep = realpathSync(mkdtempSync(join(tmpdir(), "linked-sources-")));
  onTestFinished(() => rmSync(dep, { recursive: true, force: true }));
  const save = (name: string, text: string) => writeFileSync(join(dep, name), text);
  save("package.json", '{"name":"dep","version":"1.0.0","type":"module"}');
  for (const [name, text] of Object.entries(files)) save(name, text);
  const own = { [mod.path]: readsTest("dep", "new"), ...more };
  // With coverage, as in the daemon: that reads the test's modules before a run.
  const fx = await openFixture("basic", own, covering({}).create);
  mkdirSync(join(fx.root, "node_modules"), { recursive: true });
  symlinkSync(dep, join(fx.root, "node_modules/dep"));
  symlinkSync(join(modules, vitest), join(fx.root, "node_modules/vitest"));
  const run = async () => {
    const report = await fx.adapter.run([mod], fx.runOptions());
    // A file whose inputs moved in the run is not among these.
    expect(report.completedFiles).toEqual([mod]);
    return outcomes(report);
  };
  return { save, run, list: () => fx.adapter.closure(mod) };
}

describe.each(["vitest", "vitest-4.1"])("%s and a package linked from outside", SLOW, (vitest) => {
  it.each([36, 150])("runs what was saved %d ms after the listing loaded it", async (ms) => {
    const { save, run, list } = await linked(vitest, { "index.js": which("old") });
    await list();
    await sleep(ms);
    save("index.js", which("new"));
    expect(await run()).toEqual(["pass"]);
    save("index.js", which("old"));
    expect(await run()).toEqual(["fail"]);
  });

  it("does so for a module that only another module of the package loads", async () => {
    const { save, run, list } = await linked(vitest, {
      "index.js": 'export * from "./inner.js";\n',
      "inner.js": which("old"),
    });
    await list();
    save("inner.js", which("new"));
    expect(await run()).toEqual(["pass"]);
    save("inner.js", which("old"));
    expect(await run()).toEqual(["fail"]);
  });

  it("keeps the result of a run that writes a module of the package itself", async () => {
    const { run } = await linked(vitest, {
      "index.js": [
        'import { writeFileSync } from "node:fs";',
        'export { which } from "./built.js";',
        "const text = \"export const which = 'new';//\" + process.hrtime.bigint();",
        'writeFileSync(new URL("./built.js", import.meta.url), text);',
        "",
      ].join("\n"),
      "built.js": which("new"),
    });
    expect(await run()).toEqual(["pass"]);
    expect(await run()).toEqual(["pass"]);
  });

  // Before the run nothing has changed on disk since the listing loaded it.
  it("runs what a globalSetup builds in the package at the start of the run", async () => {
    const { run, list } = await linked(
      vitest,
      {
        "index.js": 'export * from "./built.js";\n',
        "source.js": which("new"),
        "built.js": which("old"),
      },
      {
        "test/global-setup.ts": `${COPY}${build("../node_modules/dep/")}export default build;\n`,
      },
    );
    await list();
    expect(await run()).toEqual(["pass"]);
  });

  it("runs what the package builds itself before it loads it", async () => {
    const { save, run, list } = await linked(vitest, {
      "index.js": `${COPY}${build("./")}build();\nexport const { which } = await import("./built.js");\n`,
      "source.js": which("new"),
      "built.js": which("old"),
    });
    await list();
    expect(await run()).toEqual(["pass"]);
    save("source.js", which("old"));
    expect(await run()).toEqual(["fail"]);
  });
});
