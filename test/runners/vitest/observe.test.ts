import { symlinkSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/**
 * The `observed` fixture: runtime.test.ts reads, spawns, starts a Worker and lists (task 001-132),
 * and lists recursively (001-139). What the child and the grandchild load is `direct` (016 D4,
 * row 016-22); what they read and what the test's own Worker loads is not.
 */
const observing = (root: string) => createVitestAdapter({ root, observe: () => true });

const RUNTIME_READS = [
  "data/grand.txt",
  "data/input.txt",
  "data/worker.txt",
  "scripts/child.mjs",
  "scripts/grandchild.mjs",
  "scripts/worker.mjs",
];

describe("vitest adapter: observed runtime inputs", SLOW, () => {
  it.each(["forks", "threads"])(
    "under %s, sees the data file, an env {} child and grandchild, a Worker and the listings, and marks what the processes loaded",
    async (pool) => {
      const fx = await openFixture("observed", {}, observing);
      const runtime = ref("test/runtime.test.ts", pool);
      const plain = ref("test/plain.test.ts", pool);
      const report = await fx.adapter.run([runtime, plain], fx.runOptions());

      expect(report.end).toBe("completed");
      expect(report.results.every((r) => r.outcome === "pass")).toBe(true);
      const seen = report.observed?.find((o) => o.testFile.path === runtime.path);
      expect(seen?.testFile).toEqual(runtime);
      for (const path of RUNTIME_READS) expect(seen?.paths).toContain(path);
      expect(seen?.directories).toEqual(["data/listed", "data/tree"]);
      expect(seen?.recursive).toEqual(["data/tree"]);
      expect(seen?.direct).toEqual(["scripts/child.mjs", "scripts/grandchild.mjs"]);
      const other = report.observed?.find((o) => o.testFile.path === plain.path);
      for (const path of RUNTIME_READS) expect(other?.paths ?? []).not.toContain(path);
      expect(other?.direct).toBeUndefined();
    },
  );

  it.each(["forks", "threads"])(
    "under %s, keeps review wave 12d's probes passing and sees what they read (task 001-135)",
    async (pool) => {
      const fx = await openFixture("observed", {}, observing);
      symlinkSync("target.txt", join(fx.root, "data/alias.txt"));
      symlinkSync("real", join(fx.root, "data/linked"));
      const reach = ref("test/reach.test.ts", pool);
      const report = await fx.adapter.run([reach], fx.runOptions());

      expect(report.end).toBe("completed");
      expect(report.results).toHaveLength(4);
      // B6 among them: an invalid spawnSync still throws
      expect.soft(report.results.filter((r) => r.outcome !== "pass")).toEqual([]);
      const seen = report.observed?.find((o) => o.testFile.path === reach.path)?.paths;
      const reads = (b: string, paths: string[]) =>
        expect.soft(seen, b).toEqual(expect.arrayContaining(paths));
      // the link and the bytes read
      reads("B2", [
        "data/alias.txt",
        "data/target.txt",
        "data/linked/inner.txt",
        "data/real/inner.txt",
      ]);
      reads("B3", ["data/rplus.txt", "data/rdwr.txt", "data/handle.txt"]);
      // the SHARE_ENV thread and its child
      reads("B4", [
        "scripts/shared.cjs",
        "data/shared.txt",
        "scripts/descendant.cjs",
        "data/descendant.txt",
      ]);
    },
  );

  it("records a worktree that lies inside the temp directory", async () => {
    // A daemon's TMPDIR is its own directory; a test or session may put the worktree below it.
    const fx = await openFixture("observed");
    const saved = process.env.TMPDIR;
    onTestFinished(() => {
      if (saved === undefined) delete process.env.TMPDIR;
      else process.env.TMPDIR = saved;
    });
    // Vitest puts folders with made-up names there. Only below the made-up name of `fx` does
    // Squeal know them as such, so beside it a run on another machine never gave a result.
    process.env.TMPDIR = fx.root;
    const inside = await openFixture("observed", {}, observing, fx.root);
    const report = await inside.adapter.run(
      [ref("test/runtime.test.ts", "forks")],
      inside.runOptions(),
    );
    expect(report.observed?.[0]?.paths).toContain("data/input.txt");
  });

  // Row 032-1329: Vitest copies modules into `<temporary folder>/<random>`. Nobody asks for that
  // name again. What is beside it is the test's, also in the same temporary folder.
  it.each([
    ["forks", true],
    ["threads", true],
    ["forks", false],
  ])(
    "under %s, leaves out Vitest's own folder when the config puts the temporary one into the project (a workspace: %s)",
    async (pool, workspace) => {
      const saved = process.env.TMPDIR;
      onTestFinished(() => {
        if (saved === undefined) delete process.env.TMPDIR;
        else process.env.TMPDIR = saved;
      });
      const test = { name: pool, pool, include: ["test/*.test.ts"] };
      const files = {
        ".tmp/fixed/f": "x",
        // As an earlier Vitest would have named its own.
        ".tmp/V1StGXR8_Z5jdHi6B-myT/ssr/f": "y",
        "vitest.config.ts": `process.env.TMPDIR = import.meta.dirname + "/.tmp";
export default ${JSON.stringify({ test: workspace ? { projects: [{ test }] } : test })};`,
        "src/a.ts": "export const a = 1;",
        "test/temp.test.ts": `import { readdirSync, readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { a } from "../src/a.js";
const temp = import.meta.dirname + "/../.tmp";
it("reads what is its own", () => {
  expect(readFileSync(temp + "/fixed/f", "utf8")).toBe("x");
  expect(readFileSync(temp + "/V1StGXR8_Z5jdHi6B-myT/ssr/f", "utf8")).toBe("y");
  expect(readdirSync(temp).length + a).toBeGreaterThan(1);
});`,
      };
      const fx = await openFixture("observed", files, observing);
      const report = await fx.adapter.run([ref("test/temp.test.ts", pool)], fx.runOptions());
      expect(report.results.map((r) => [r.outcome, r.errors])).toEqual([["pass", []]]);
      const seen = report.observed?.[0];
      expect(seen?.paths.filter((path) => path.startsWith(".tmp"))).toEqual([
        ".tmp/V1StGXR8_Z5jdHi6B-myT/ssr/f",
        ".tmp/fixed/f",
      ]);
      expect(seen?.directories).toEqual([".tmp"]);
      // The environment hash has nothing of the made-up name.
      const [observed] = await fx.adapter.environment();
      const off = await openFixture("observed", files);
      const [plain] = await off.adapter.environment();
      expect(observed?.resolvedConfig).toBe(plain?.resolvedConfig);
    },
  );

  // What a setup puts beside Vitest's copies is the test's: here a link to what an edit changes.
  it("keeps what is in Vitest's own folder and is no copy of a module", async () => {
    const saved = process.env.TMPDIR;
    onTestFinished(() => {
      if (saved === undefined) delete process.env.TMPDIR;
      else process.env.TMPDIR = saved;
    });
    const name = "0".repeat(40);
    const files = {
      "data/one": "1",
      [`data/${name}`]: "2",
      "vitest.config.ts": `process.env.TMPDIR = import.meta.dirname + "/.tmp";
export default { test: { pool: "forks", globalSetup: ["setup.ts"], include: ["test/*.test.ts"] } };`,
      "setup.ts": `import { mkdirSync, symlinkSync, writeFileSync } from "node:fs";
export default ({ tmpDir, provide }) => {
  mkdirSync(tmpDir + "/ssr", { recursive: true });
  for (const at of ["/fixtures", "/ssr/fixtures"]) symlinkSync(import.meta.dirname + "/data", tmpDir + at);
  writeFileSync(tmpDir + "/ssr/plain", "3");
  provide("own", tmpDir);
};`,
      "test/own.test.ts": `import { readFileSync } from "node:fs";
import { expect, inject, it } from "vitest";
const read = (path) => readFileSync(inject("own") + path, "utf8");
it("reads", () => {
  expect(read("/fixtures/one") + read("/fixtures/${name}")).toBe("12");
  expect(read("/ssr/fixtures/one") + read("/ssr/plain")).toBe("13");
});`,
    };
    const fx = await openFixture("observed", files, observing);
    const report = await fx.adapter.run([ref("test/own.test.ts")], fx.runOptions());
    expect(report.results.map((r) => [r.outcome, r.errors])).toEqual([["pass", []]]);
    const seen = report.observed?.[0]?.paths.filter((path) => path.startsWith(".tmp/"));
    expect(seen?.map((path) => path.split("/").slice(2).join("/"))).toEqual([
      `fixtures/${name}`,
      "fixtures/one",
      "ssr/fixtures/one",
      "ssr/plain",
    ]);
  });

  it("observes nothing while observation is off, and changes no environment", async () => {
    const off = await openFixture("observed");
    const report = await off.adapter.run([ref("test/runtime.test.ts", "forks")], off.runOptions());
    expect(report.end).toBe("completed");
    expect(report.observed).toBeUndefined();
    const [environment] = await off.adapter.environment();
    expect(environment?.adapterVersion).toBe(off.adapter.adapterVersion);

    const on = await openFixture("observed", {}, observing);
    const [observed] = await on.adapter.environment();
    expect(observed?.adapterVersion).not.toBe(environment?.adapterVersion);
    expect(observed?.resolvedConfig).toBe(environment?.resolvedConfig);
  });

  it("keeps the recorder's per-instance env out of a root project's resolved config", async () => {
    // Vitest copies the `env` option into a root project's config; `observed` uses `projects`.
    const off = await openFixture("basic");
    const first = await openFixture("basic", {}, observing);
    const second = await openFixture("basic", {}, observing);
    const config = async (fx: typeof off) => (await fx.adapter.environment())[0]?.resolvedConfig;
    const expected = await config(off);
    expect(await config(first)).toBe(expected);
    expect(await config(second)).toBe(expected);
  });

  it("follows the policy: switching it on recreates the instance with the recorder", async () => {
    let enabled = false;
    const fx = await openFixture("observed", {}, (root) =>
      createVitestAdapter({ root, observe: () => enabled }),
    );
    const runtime = ref("test/runtime.test.ts", "forks");
    expect((await fx.adapter.run([runtime], fx.runOptions())).observed).toBeUndefined();
    enabled = true;
    const report = await fx.adapter.run([runtime], fx.runOptions());
    expect(report.observed?.[0]?.paths).toContain("data/input.txt");
  });
});
