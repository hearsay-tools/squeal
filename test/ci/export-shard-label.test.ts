import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { readPart } from "../../src/core/ci/parts.js";
import { decodeBundle } from "../../src/core/store/transfer-bundle.js";
import { ci, cloneOf, committed, scratch, VITEST } from "./fixture.js";

/*
 * Spec 018 D39, row 018-98: `squeal ci record --shard i/n` without
 * `--select` labels the parts of a split the command made itself (Squeal's
 * own CI splits by file list, `scripts/ci-shard.mjs`), filters nothing, and
 * `ci export` takes the six labelled parts as one bundle. Shard 6 runs two
 * processes over disjoint files, as Squeal's CI runs the dispose race apart.
 * A file in two shards, a missing shard and a mixed count each refuse.
 */

const NAMES = ["a", "b", "c", "d", "e", "f", "g"];

function fixture(dir: string): string {
  return committed(dir, {
    "package.json": JSON.stringify({ name: "ci-shard-label", private: true, type: "module" }),
    "vitest.config.ts": `import { defineConfig } from "vitest/config";\nexport default defineConfig({ test: { include: ["test/**/*.test.ts"] } });\n`,
    ...Object.fromEntries(
      NAMES.map((name) => [
        `test/${name}.test.ts`,
        `import { expect, it } from "vitest";\nit("${name}", () => {\n  expect("${name}").toBe("${name}");\n});\n`,
      ]),
    ),
  });
}

/** `ci record --shard <label> --out <out> -- vitest run <files>` in `root`, as in CI. */
async function record(root: string, out: string, label: string, files: readonly string[]) {
  const command = [process.execPath, VITEST, "run", ...files.map((f) => `test/${f}.test.ts`)];
  const recorded = await ci(["record", "--out", out, "--shard", label, "--", ...command], root, {
    ...process.env,
    CI: "true",
  });
  expect(recorded.code, recorded.said).toBe(0);
  return recorded;
}

/** The six shards' file lists; shard 6 runs `f` and then `g` in a second process. */
const SPLIT: readonly (readonly string[])[] = [["a"], ["b"], ["c"], ["d"], ["e"], ["f"]];

/** A copy of the parts in `out` without the ones `drop` names by shard index, beside it. */
function partsWithout(out: string, drop: (index: number) => boolean, name: string): string {
  const kept = join(dirname(out), name);
  mkdirSync(kept);
  for (const file of readdirSync(out)) {
    const part = readPart(join(out, file));
    if (typeof part === "string") throw new Error(part);
    if (!drop(part.header.shard.index)) cpSync(join(out, file), join(kept, file));
  }
  return kept;
}

describe("ci record --shard without --select (spec 018 D39, row 018-98)", () => {
  it("labels six disjoint shards, filters nothing, and exports them as one bundle", {
    timeout: 300_000,
  }, async () => {
    const origin = fixture(scratch("ci-shard-label"));
    const out = join(dirname(origin), "parts");
    for (const [at, files] of SPLIT.entries()) await record(origin, out, `${at + 1}/6`, files);
    await record(origin, out, "6/6", ["g"]);

    const parts = readdirSync(out).map((file) => {
      const part = readPart(join(out, file));
      if (typeof part === "string") throw new Error(part);
      return part;
    });
    const byShard = parts
      .map((p) => `${p.header.shard.index}/${p.header.shard.count}:${p.testFiles[0]?.path}`)
      .sort();
    // Each process ran only the files its command named: no file of another shard, none dropped.
    expect(byShard).toEqual([
      "1/6:test/a.test.ts",
      "2/6:test/b.test.ts",
      "3/6:test/c.test.ts",
      "4/6:test/d.test.ts",
      "5/6:test/e.test.ts",
      "6/6:test/f.test.ts",
      "6/6:test/g.test.ts",
    ]);
    expect(parts.every((p) => p.header.shard.labelled === true)).toBe(true);
    expect(parts.every((p) => p.testFiles.length === 1)).toBe(true);

    const job = cloneOf(origin, "export");
    const written = join(dirname(origin), "results.json.gz");
    const exported = await ci(["export", "--parts", out, "--out", written], job);
    expect(exported.code, exported.said).toBe(0);
    expect(exported.said).toContain(`Exported 7 test files, 14 results, to ${written}.`);
    const bundle = decodeBundle(readFileSync(written));
    if (typeof bundle === "string") throw new Error(bundle);
    expect(bundle.testFiles.map((f) => f.path).sort()).toEqual(
      NAMES.map((n) => `test/${n}.test.ts`),
    );

    // A missing shard refuses the set.
    const gap = partsWithout(out, (index) => index === 4, "gap");
    const missing = await ci(["export", "--parts", gap, "--out", written], job);
    expect(missing.code, missing.said).not.toBe(0);
    expect(missing.said).toContain("no part of shard 4/6");

    // A file two shards ran refuses the set, naming the file and both shards.
    const twice = join(dirname(origin), "twice");
    cpSync(out, twice, { recursive: true });
    await record(origin, twice, "3/6", ["a"]);
    const duplicate = await ci(["export", "--parts", twice, "--out", written], job);
    expect(duplicate.code, duplicate.said).not.toBe(0);
    expect(duplicate.said).toMatch(
      /test file test\/a\.test\.ts is in two parts: \S+ \(shard [13]\/6\) and \S+ \(shard [13]\/6\)/,
    );

    // A part of another shard count refuses the set.
    const mixed = partsWithout(out, (index) => index === 6, "mixed");
    await record(origin, mixed, "6/7", ["f", "g"]);
    const counts = await ci(["export", "--parts", mixed, "--out", written], job);
    expect(counts.code, counts.said).not.toBe(0);
    expect(counts.said).toContain("the parts come from runs of 6, 7 shards");
    rmSync(written, { force: true });
  });
});
