import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { SELECT_FORMAT, type SelectPlan } from "../../../src/core/ci/select-types.js";
import { selectSlice, shardMismatch } from "../../../src/runners/vitest/ci-select.js";

/*
 * Spec 018 D39 (row 018-92): the hook's filter (`select-filter.cjs`) on a
 * stand-in Vitest instance, and the slice `ci record` hands it. The real
 * runs are `ci-record-select.test.ts`'s.
 */

interface Spec {
  readonly project: { readonly name: string };
  readonly moduleId: string;
}
interface Selection {
  readonly shard: { index: number; count: number } | null;
  readonly kept: Set<string>;
}
const filter = createRequire(import.meta.url)(
  "../../../src/runners/vitest/ci-runtime/select-filter.cjs",
) as {
  SELECT_VARIABLE: string;
  applySelect(vitest: unknown, filters: unknown, slice: unknown): Selection | string;
  hashShard(key: string, count: number): number;
  readSlice(env: NodeJS.ProcessEnv): unknown;
  selectedShard(selection: Selection): unknown;
};

const ROOT = "/repo";
const spec = (project: string, path: string): Spec => ({
  project: { name: project },
  moduleId: `${ROOT}/${path}`,
});
const SPECS = [
  spec("alpha", "test/a.test.ts"),
  spec("alpha", "test/xa.test.ts"),
  spec("alpha", "test/b.test.ts"),
  spec("beta", "beta/d.test.ts"),
  { project: { name: "alpha" }, moduleId: "/elsewhere/e.test.ts" },
];

/** A stand-in instance: its spec list and config, as Vitest 4.1.10 and 5.0.3 hold them. */
function vitest(config: Record<string, unknown> = {}) {
  return {
    config: { ...config },
    specifications: {
      async getRelevantTestSpecifications(_filters: unknown) {
        return SPECS;
      },
    },
  };
}

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** The slice as `ci record` writes it, read back as the hook reads it. */
function slice(value: unknown) {
  const dir = mkdtempSync(join(tmpdir(), "squeal-select-"));
  temps.push(dir);
  const file = join(dir, "select.json");
  writeFileSync(file, JSON.stringify(value));
  return filter.readSlice({ [filter.SELECT_VARIABLE]: file });
}

const names = (specs: readonly Spec[]) => specs.map((s) => `${s.project.name}:${s.moduleId}`);

describe("the hook's --select filter (spec 018 D39)", () => {
  it("leaves out kept keys only, then keeps assigned and unknown specs by shard", async () => {
    const run = vitest();
    const read = slice({
      root: ROOT,
      shard: { index: 1, count: 2 },
      drop: ["alpha\0test/a.test.ts"],
      assigned: [
        ["alpha\0test/xa.test.ts", 1],
        ["alpha\0test/b.test.ts", 2],
      ],
    });
    const selection = filter.applySelect(run, [], read);
    if (typeof selection === "string") throw new Error(selection);
    const kept = await run.specifications.getRelevantTestSpecifications([]);
    const here = (key: string) => filter.hashShard(key, 2) === 1;
    expect(names(kept)).toEqual([
      "alpha:/repo/test/xa.test.ts",
      ...(here("beta\0beta/d.test.ts") ? ["beta:/repo/beta/d.test.ts"] : []),
      // Outside the root: split by its absolute id.
      ...(here("alpha\0/elsewhere/e.test.ts") ? ["alpha:/elsewhere/e.test.ts"] : []),
    ]);
    expect(run.config.passWithNoTests).toBe(true);
    expect(filter.selectedShard(selection)).toEqual({ index: 1, count: 2, kept: 1 });
  });

  it("without a shard leaves out kept keys and runs the rest; header 1/1", async () => {
    const run = vitest();
    const selection = filter.applySelect(
      run,
      [],
      slice({ root: ROOT, shard: null, drop: ["alpha\0test/a.test.ts"], assigned: [] }),
    );
    if (typeof selection === "string") throw new Error(selection);
    expect(await run.specifications.getRelevantTestSpecifications([])).toHaveLength(4);
    expect(filter.selectedShard(selection)).toEqual({ index: 1, count: 1, kept: 1 });
  });

  it("splits every spec by hash into exactly one of n shards", async () => {
    const seen: string[] = [];
    for (let index = 1; index <= 3; index++) {
      const run = vitest();
      filter.applySelect(
        run,
        [],
        slice({ root: ROOT, shard: { index, count: 3 }, drop: [], assigned: [] }),
      );
      seen.push(...names(await run.specifications.getRelevantTestSpecifications([])));
    }
    expect(seen.sort()).toEqual(names(SPECS).sort());
  });

  it.each([
    ["file filters", [["test/a"]], {}, "the command names test files (test/a)"],
    ["Vitest's --shard", [[]], { shard: { index: 1, count: 2 } }, "its own --shard 1/2"],
    ["--changed", [[]], { changed: "HEAD" }, "runs with --changed"],
    ["--related", [undefined], { related: ["src/x.ts"] }, "runs with --related"],
  ])("refuses under %s and leaves the run as it is", async (_name, [filters], config, why) => {
    const run = vitest(config);
    const before = run.specifications.getRelevantTestSpecifications;
    const read = slice({ root: ROOT, shard: { index: 1, count: 2 }, drop: [], assigned: [] });
    const refused = filter.applySelect(run, filters, read);
    expect(refused).toContain(why);
    expect(refused).toContain("--select is not applied");
    expect(run.specifications.getRelevantTestSpecifications).toBe(before);
    expect(run.config.passWithNoTests).toBeUndefined();
  });

  it("refuses a Vitest without the spec list it filters", () => {
    const read = slice({ root: ROOT, shard: null, drop: [], assigned: [] });
    expect(filter.applySelect({ config: {} }, [], read)).toContain(
      "specifications.getRelevantTestSpecifications",
    );
  });

  it("reads no slice without the variable and throws on one that does not read", () => {
    expect(filter.readSlice({})).toBeNull();
    expect(() => slice({ root: ROOT, shard: { index: 3, count: 2 } })).toThrow(/shard 3\/2/);
  });
});

const PLAN: SelectPlan = {
  format: SELECT_FORMAT,
  to: { commit: null },
  exports: [],
  full: false,
  reasons: [],
  projects: [
    {
      project: "alpha",
      runner: "vitest",
      full: false,
      reasons: [],
      selected: [{ path: "test/b.test.ts", reason: "closure", estimatedMs: 1 }],
      kept: ["test/a.test.ts"],
      keptCount: 1,
      unknownDurations: 0,
    },
    {
      project: "gamma",
      runner: "vitest",
      full: true,
      reasons: ["global-trigger: pnpm-lock.yaml"],
      selected: [{ path: "g/x.test.ts", reason: "global-trigger", estimatedMs: 1 }],
      kept: ["g/ignored.test.ts"],
      keptCount: 0,
      unknownDurations: 0,
    },
    {
      project: "alpha-node",
      runner: "node-test",
      full: false,
      reasons: [],
      selected: [],
      kept: ["n/a.test.js"],
      keptCount: 1,
      unknownDurations: 0,
    },
  ],
  shards: [
    {
      index: 1,
      count: 2,
      estimatedMs: 1,
      files: [
        { project: "alpha", path: "test/b.test.ts" },
        { project: "alpha-node", path: "n/b.test.js" },
      ],
    },
    { index: 2, count: 2, estimatedMs: 1, files: [{ project: "gamma", path: "g/x.test.ts" }] },
  ],
};

describe("the slice ci record hands the hook", () => {
  it("drops kept files of non-full Vitest projects and places the shards' Vitest files", () => {
    expect(selectSlice(PLAN, { index: 2, count: 2 }, [], "/r")).toEqual({
      root: "/r",
      shard: { index: 2, count: 2 },
      drop: ["alpha\0test/a.test.ts"],
      assigned: [
        ["alpha\0test/b.test.ts", 1],
        ["gamma\0g/x.test.ts", 2],
      ],
    });
  });

  it("keeps to --project's projects, and places nothing without a shard", () => {
    expect(selectSlice(PLAN, null, ["gamma"], "/r")).toEqual({
      root: "/r",
      shard: null,
      drop: [],
      assigned: [],
    });
  });

  it("splits by hash alone when the manifest did not read, and filters nothing without a shard", () => {
    expect(selectSlice(null, { index: 1, count: 4 }, [], "/r")).toEqual({
      root: "/r",
      shard: { index: 1, count: 4 },
      drop: [],
      assigned: [],
    });
    expect(selectSlice(null, null, [], "/r")).toBeNull();
  });

  it("names a --shard count the manifest's shards disagree with", () => {
    expect(shardMismatch(PLAN, { index: 1, count: 3 })).toBe(
      "--shard 1/3 disagrees with the manifest's 2 shards",
    );
    expect(shardMismatch(PLAN, { index: 2, count: 2 })).toBeNull();
    expect(shardMismatch(PLAN, null)).toBeNull();
    expect(shardMismatch({ ...PLAN, shards: [] }, { index: 1, count: 5 })).toBeNull();
  });
});
