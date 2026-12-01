import { describe, expect, it } from "vitest";
import { fewest, widest, widthOver } from "../../src/core/scheduler/tier-width.js";
import type { TierFile } from "../../src/core/scheduler/tiers.js";
import type { ProjectName, RelativePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";

function ref(path: string, project = "unit"): TestFileRef {
  return { project: project as ProjectName, path: path as RelativePath };
}

function tierFile(testFile: TestFileRef): TierFile {
  return { file: { ref: testFile, durationMs: null } } as TierFile;
}

describe("widthOver", () => {
  it("returns 0 for an empty list", () => {
    const calls: number[] = [];
    expect(
      widthOver(
        (_file, grant) => {
          calls.push(grant);
          return grant;
        },
        [],
        4,
      ),
    ).toBe(0);
    expect(calls).toEqual([]);
  });

  it("returns 1 for a single file even when its runner reports 0 or more than 1", () => {
    const one = [ref("a.test.ts")];
    expect(widthOver(() => 0, one, 1)).toBe(1);
    expect(widthOver(() => 1, one, 1)).toBe(1);
    expect(widthOver(() => 4, one, 4)).toBe(1);
  });

  it("takes the widest file's width below the file count and clamps to the file count above it", () => {
    const refs = [ref("a.test.ts"), ref("b.test.ts"), ref("c.test.ts"), ref("d.test.ts")];
    const perFile = new Map<string, number>([
      ["a.test.ts", 1],
      ["b.test.ts", 3],
      ["c.test.ts", 2],
      ["d.test.ts", 0],
    ]);
    expect(widthOver((file) => perFile.get(file.path) ?? 0, refs, 4)).toBe(3);

    const grants: number[] = [];
    expect(
      widthOver(
        (file, grant) => {
          grants.push(grant);
          return file.path === "c.test.ts" ? 9 : 2;
        },
        refs,
        2,
      ),
    ).toBe(4);
    expect(grants).toEqual([2, 2, 2, 2]);
  });

  it("floors below-1 widths at 1 for non-empty lists", () => {
    const refs = [ref("a.test.ts"), ref("b.test.ts")];
    expect(widthOver(() => 0, refs, 2)).toBe(1);
  });

  it("matches widest at grant = refs.length and fewest at grant = 1", () => {
    const refs = [ref("a.test.ts"), ref("b.test.ts"), ref("c.test.ts")];
    const picked = refs.map(tierFile);
    const traits = {
      tierWidth: (file: TestFileRef, grant: number) =>
        file.path === "b.test.ts" ? Math.max(2, grant) : 1,
      tierPart: () => "unit",
    };
    expect(widest(traits, picked)).toBe(
      widthOver((file, grant) => traits.tierWidth(file, grant), refs, refs.length),
    );
    expect(fewest(traits, picked)).toBe(
      widthOver((file, grant) => traits.tierWidth(file, grant), refs, 1),
    );
  });
});
