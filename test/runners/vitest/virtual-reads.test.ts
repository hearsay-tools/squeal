import { existsSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import type { RelativePath } from "../../../src/core/types/common.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-772: a plugin reads files for a virtual module in the runner's
 * process, where no recorder looks. The report names them for each test file
 * that reaches the module, so that its key follows them.
 */

const CONFIG = (setup: string) => `import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const code = {
  "virtual:hub": () => 'export const load = () => import("@gone"); export const there = () => import("@there");',
  "virtual:data": (plugin) => {
    const text = [at("./src/data.txt"), at("./src/none.txt")].map((file) => {
      plugin.addWatchFile(file);
      return existsSync(file) ? readFileSync(file, "utf8") : "nothing";
    });
    return "export const text = " + JSON.stringify(text.join());
  },
};
export default defineConfig({
  resolve: { alias: { "@gone": at("./src/gone"), "@there": at("./src/there.mjs") } },
  test: { setupFiles: ${setup} },
  plugins: [{
    name: "virtual",
    resolveId: (id) => (id in code ? "\\0" + id : undefined),
    load(id) { return id.startsWith("\\0virtual:") ? code[id.slice(1)](this) : undefined; },
  }],
});
`;
const FILES = {
  "vitest.config.ts": CONFIG("[]"),
  "src/there.mjs": "export const x = 1;\n",
  "src/data.txt": "data",
  "setup.ts": 'import "virtual:data";\n',
  "src/look.ts": 'export { load } from "virtual:hub";\n',
  "test/hub.test.ts": `import { expect, it } from "vitest";
import { load } from "../src/look";
it("is missing", async () => { await expect(load()).rejects.toThrow(); });
`,
  "test/data.test.ts": `import { expect, it } from "vitest";
import { text } from "virtual:data";
it("has both", () => { expect(text).toBe("data,nothing"); });
`,
  "test/held.test.ts": `import { existsSync, writeFileSync } from "node:fs";
import { it } from "vitest";
import "virtual:data";
const at = (name: string) => import.meta.dirname + "/../" + name;
it("waits", async () => {
  writeFileSync(at("started"), "");
  while (!existsSync(at("go"))) await new Promise((done) => setTimeout(done, 20));
}, 60_000);
`,
  "test/plain.test.ts": 'import { it } from "vitest"; it("passes", () => {});\n',
};
const DATA = ["src/data.txt", "src/none.txt"];

describe("what plugins read for virtual modules (032-772)", SLOW, () => {
  type Fixture = Awaited<ReturnType<typeof openFixture>>;
  const looked = async (
    names: readonly string[],
    { setup = "[]", during }: { setup?: string; during?: (fx: Fixture) => Promise<void> } = {},
  ) => {
    const fx = await openFixture("basic", { ...FILES, "vitest.config.ts": CONFIG(setup) }, (root) =>
      createVitestAdapter({ root, observe: () => true }),
    );
    await sleep(60); // Older than the load by more than a file's time is precise.
    const run = fx.adapter.run(
      names.map((name) => ref(`test/${name}.test.ts`)),
      fx.runOptions(),
    );
    await during?.(fx);
    const report = await run;
    expect(report.failure).toBeNull();
    expect(report.results.map((r) => r.outcome)).toEqual(names.map(() => "pass"));
    return names.map((name) => {
      const seen = report.observed?.find((o) => o.testFile.path === `test/${name}.test.ts`);
      return seen?.paths.filter((path) => /^src\/(data|none|gone|there)/.test(path)).sort();
    });
  };

  it("is named for the test files that reach the module, and no other", async () => {
    const [data, hub, plain] = await looked(["data", "hub", "plain"]);
    expect(data).toEqual(DATA);
    // Every path that would resolve the missing import; not the one that is there.
    expect(hub).toEqual(expect.arrayContaining(["src/gone", "src/gone.ts", "src/gone/index.ts"]));
    expect(hub?.filter((path) => !path.startsWith("src/gone"))).toEqual([]);
    expect(plain).toEqual([]);
  });

  it("is named for every test file when a setup file reaches the module", async () => {
    // One of them imports it too.
    expect(await looked(["data", "plain"], { setup: '["./setup.ts"]' })).toEqual([DATA, DATA]);
  });

  it("is named when the module's code was dropped during the run", async () => {
    const [held] = await looked(["held"], {
      during: async (fx) => {
        while (!existsSync(join(fx.root, "started"))) await sleep(20);
        // Named, with its bytes as they were: Vite drops the module that declared it.
        await fx.adapter.invalidate([{ path: "src/data.txt" as RelativePath, kind: "change" }]);
        fx.write("go", "");
      },
    });
    expect(held).toEqual(expect.arrayContaining(DATA));
  });
});
