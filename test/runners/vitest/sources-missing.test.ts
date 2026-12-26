import { mkdirSync, renameSync, rmSync } from "node:fs";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { createVitest, type Vitest } from "vitest/node";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { SourceStamps } from "../../../src/runners/vitest/sources.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/*
 * Row 032-772: a virtual module that imports a missing file. The file was
 * taken for one its plugin had read and that has gone since, after every run:
 * no test that reaches it, by the virtual module or not, ever had a result.
 */

const CONFIG = `import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
const gone = fileURLToPath(new URL("./src/gone.mjs", import.meta.url));
export default defineConfig({
  resolve: { alias: { "@gone": gone } },
  plugins: [{
    name: "hub",
    resolveId: (id) => (id === "virtual:hub" ? "\\0virtual:hub" : undefined),
    load: (id) => (id === "\\0virtual:hub" ? 'export const load = () => import("@gone");' : undefined),
  }],
});
`;
const FILES = {
  "vitest.config.ts": CONFIG,
  "src/there.mjs": "export const x = 1;\n",
  "test/hub.test.ts": `import { expect, it } from "vitest";
import { load } from "virtual:hub";
it("is missing", async () => { await expect(load()).rejects.toThrow(); });
`,
  "test/alias.test.ts": `import { it } from "vitest";
import "@gone";
it("never runs", () => {});
`,
};

/** A folder changed so long ago that a load after it is known to be later. */
const settled = () => sleep(60);

describe("a virtual module that imports a missing file (032-772)", SLOW, () => {
  it("gives each test that reaches the file its result, run after run", async () => {
    const fx = await openFixture("basic", FILES, (root) =>
      createVitestAdapter({ root, observe: () => true }),
    );
    await settled();
    const files = [ref("test/alias.test.ts"), ref("test/hub.test.ts")];
    for (let run = 0; run < 2; run++) {
      const report = await fx.adapter.run(files, fx.runOptions());
      expect(report.failure).toBeNull();
      expect(report.completedFiles).toEqual(files);
      expect(report.fileErrors.map((e) => e.testFile)).toEqual([ref("test/alias.test.ts")]);
      expect(report.results.map((r) => r.outcome)).toEqual(["pass"]);
    }
  });

  // No key follows the file then, so a result would stand when it comes.
  it("gives no result where the run's reads are not recorded", async () => {
    const fx = await openFixture("basic", FILES);
    await settled();
    const report = await fx.adapter.run([ref("test/hub.test.ts")], fx.runOptions());
    expect(report.failure).toMatch(/src\/gone\.mjs changed on disk/);
    expect(report.completedFiles).toEqual([]);
  });

  const inside = async (
    body: (at: {
      fx: Awaited<ReturnType<typeof openFixture>>;
      vitest: Vitest;
      stamps: SourceStamps;
      file: AbsolutePath;
    }) => Promise<void>,
  ) => {
    const fx = await openFixture("basic", FILES);
    const root = fx.root as AbsolutePath;
    await settled();
    const vitest = await createVitest("test", { root, watch: false, reporters: [] });
    try {
      const stamps = new SourceStamps(new WorktreePaths(root));
      stamps.attach(vitest);
      await vitest.projects[0]?.vite.environments.ssr?.transformRequest("virtual:hub");
      await body({ fx, vitest, stamps, file: join(root, "src/gone.mjs") as AbsolutePath });
    } finally {
      await vitest.close();
    }
  };

  it("names the file when it came after the load", async () => {
    await inside(async ({ fx, vitest, stamps, file }) => {
      expect(await stamps.stale(vitest)).toEqual([]);
      fx.write("src/gone.mjs", "export const x = 2;\n");
      expect(await stamps.stale(vitest)).toEqual([file]);
    });
  });

  it("names the file when it came with an older folder", async () => {
    await inside(async ({ fx, vitest, stamps, file }) => {
      rmSync(join(fx.root, "src"), { recursive: true });
      fx.write("old/gone.mjs", "export const x = 2;\n");
      await settled();
      await stamps.stale(vitest);
      vitest.invalidateFile("\0virtual:hub");
      for (const project of vitest.projects)
        project.vite.environments.ssr?.moduleGraph.invalidateAll();
      await vitest.projects[0]?.vite.environments.ssr?.transformRequest("virtual:hub");
      expect(await stamps.stale(vitest)).toEqual([]);
      renameSync(join(fx.root, "old"), join(fx.root, "src"));
      expect(await stamps.stale(vitest)).toEqual([file]);
    });
  });

  it("names the file when it may have been there during the load", async () => {
    await inside(async ({ fx, vitest, stamps, file }) => {
      fx.write("src/gone.mjs", "export const x = 2;\n");
      rmSync(file);
      expect(await stamps.stale(vitest)).toEqual([file]);
    });
    await inside(async ({ fx, vitest, stamps, file }) => {
      // Its folder has gone since: the folder above says so.
      mkdirSync(join(fx.root, "other"));
      rmSync(join(fx.root, "src"), { recursive: true });
      expect(await stamps.stale(vitest)).toEqual([file]);
    });
  });

  /** `virtual:data` alone reaches `src/data.txt`: its plugin reads it or finds nothing, and declares it. */
  const READS = `import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
const data = fileURLToPath(new URL("./src/data.txt", import.meta.url));
export default defineConfig({
  plugins: [{
    name: "data",
    resolveId: (id) => (id === "virtual:data" ? "\\0virtual:data" : undefined),
    load(id) {
      if (id !== "\\0virtual:data") return undefined;
      this.addWatchFile(data);
      const text = existsSync(data) ? readFileSync(data, "utf8") : "nothing";
      return "export const text = " + JSON.stringify(text) + ";";
    },
  }],
});
`;
  it.each([
    { name: "changes", before: "old", after: "new" },
    { name: "goes", before: "old", after: null },
  ])("names a file that a plugin asked for and that $name after the load", async (c) => {
    const fx = await openFixture("basic", {
      "vitest.config.ts": READS,
      "src/there.mjs": "export const x = 1;\n",
      "src/data.txt": c.before,
    });
    const root = fx.root as AbsolutePath;
    const file = join(root, "src/data.txt") as AbsolutePath;
    await settled();
    const vitest = await createVitest("test", { root, watch: false, reporters: [] });
    try {
      const stamps = new SourceStamps(new WorktreePaths(root));
      stamps.attach(vitest);
      const ssr = vitest.projects[0]?.vite.environments.ssr;
      const loaded = await ssr?.transformRequest("virtual:data");
      expect(loaded?.code).toContain(c.before);
      // What it read stands, however often it is asked.
      expect(await stamps.stale(vitest)).toEqual([]);
      expect(await stamps.stale(vitest, 0)).toEqual([]);
      if (c.after === null) rmSync(file);
      else fx.write("src/data.txt", c.after);
      expect(await stamps.stale(vitest, 0)).toEqual([file]);
    } finally {
      await vitest.close();
    }
  });

  it("names a file that a plugin read and that went before the first look", async () => {
    const fx = await openFixture("basic", { "vitest.config.ts": READS, "src/data.txt": "old" });
    const root = fx.root as AbsolutePath;
    const file = join(root, "src/data.txt") as AbsolutePath;
    await settled();
    const vitest = await createVitest("test", { root, watch: false, reporters: [] });
    try {
      const stamps = new SourceStamps(new WorktreePaths(root));
      stamps.attach(vitest);
      await vitest.projects[0]?.vite.environments.ssr?.transformRequest("virtual:data");
      rmSync(file);
      expect(await stamps.stale(vitest, 0)).toEqual([file]);
    } finally {
      await vitest.close();
    }
  });
});
