import { mkdirSync, readdirSync, readFileSync, symlinkSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ciCommand } from "../../../src/cli/ci.js";
import { readPart } from "../../../src/core/ci/parts.js";
import { readSelectManifest } from "../../../src/core/ci/select-read.js";
import { bundleOf, type SelectRepo, selectRepo, TESTS } from "../../ci/select-kit.js";
import { git } from "../../shared/remote.js";
import { SLOW } from "./helpers.js";

/*
 * Spec 018 D37 to D39 (row 018-92, repair after 018-93's integration): the
 * manifest `squeal ci select --out` writes is the one `ci record --select`
 * reads. Exported durations are Vitest's, fractional milliseconds, so the
 * plan's `estimatedMs` are too; the reader once took only whole numbers
 * and refused every real plan, and every shard ran everything.
 */

const VITEST = resolve(import.meta.dirname, "../../../node_modules/vitest");

const repos: SelectRepo[] = [];
afterEach(() => {
  for (const repo of repos.splice(0)) repo.cleanup();
});

const TEST = `import { it } from "vitest";\nit("runs", () => {});\n`;

describe("ci record --select on the plan ci select wrote (spec 018 D39)", () => {
  it("reads fractional estimates and leaves out the kept files", SLOW, async () => {
    const repo = selectRepo({
      "package.json": `{"name":"plan","private":true,"type":"module"}\n`,
      ".gitignore": "node_modules\nparts-*\nplan.json\n",
      "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { name: "unit" } });\n`,
      "src/a.ts": "export const a = 1;\n",
      "src/a.test.ts": TEST,
      "src/xa.test.ts": TEST,
      "src/b.test.ts": TEST,
    });
    repos.push(repo);
    mkdirSync(join(repo.root, "node_modules"));
    symlinkSync(VITEST, join(repo.root, "node_modules/vitest"));
    repo.pushMain();
    repo.publish(
      repo.base,
      bundleOf(
        [{ project: "unit", patterns: TESTS }],
        [
          { path: "src/a.test.ts", reads: ["src/a.ts"], ms: 44.098838 },
          { path: "src/xa.test.ts", ms: 88.197676 },
          { path: "src/b.test.ts", ms: 12.5 },
        ],
      ),
    );
    git(repo.root, ["checkout", "-q", "-b", "pr"]);
    repo.commit({ "src/a.ts": "export const a = 2;\n" });

    const planned = await repo.select(["--shards", "2", "--out", "plan.json"]);
    expect(planned.code, planned.err).toBe(0);
    const plan = readSelectManifest(readFileSync(join(repo.root, "plan.json"), "utf8"));
    if (typeof plan === "string") throw new Error(plan);
    const [unit] = plan.projects;
    expect(unit?.selected).toEqual([
      { path: "src/a.test.ts", reason: "closure", estimatedMs: 44.098838 },
    ]);
    expect(unit?.kept).toEqual(["src/b.test.ts", "src/xa.test.ts"]);
    expect(plan.shards.map((s) => s.estimatedMs)).toEqual([44.098838, 0]);

    const ran: string[][] = [];
    for (const shard of ["1/2", "2/2"]) {
      const out = `parts-${shard[0]}`;
      let text = "";
      const exit = await ciCommand(
        ["record", "--out", out, "--select", "plan.json", "--shard", shard, "--"].concat([
          process.execPath,
          join(VITEST, "vitest.mjs"),
          "run",
        ]),
        {
          stdout: () => {},
          stderr: (chunk) => {
            text += chunk;
          },
          cwd: repo.root,
          env: { ...process.env, CI: "true" },
        },
      );
      expect(exit, text).toBe(0);
      expect(text).not.toContain("--select plan.json");
      const parts = readdirSync(join(repo.root, out)).map((name) => {
        const part = readPart(join(repo.root, out, name));
        if (typeof part === "string") throw new Error(part);
        return part;
      });
      expect(parts.map((p) => p.header.shard)).toEqual([
        { index: Number(shard[0]), count: 2, kept: 2 },
      ]);
      ran.push(parts.flatMap((p) => p.testFiles.map((f) => f.path)));
    }
    expect(ran).toEqual([["src/a.test.ts"], []]);
  });
});
