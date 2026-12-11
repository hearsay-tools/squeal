import { describe, expect, it } from "vitest";
import { readSelectManifest } from "../../src/core/ci/select-read.js";
import { SELECT_FORMAT, type SelectPlan } from "../../src/core/ci/select-types.js";

/*
 * Spec 018 D39 (row 018-92): `ci record --select` reads `ci select`'s plan
 * back, and a manifest that does not read is a reason, never a throw, so the
 * shard runs everything (D20.2).
 */

const PLAN: SelectPlan = {
  format: SELECT_FORMAT,
  to: { commit: "b".repeat(40) },
  exports: [
    {
      commit: "a".repeat(40),
      source: "refs/squeal/aaaa",
      squealVersion: "0.1.787",
      keyFormat: 21,
      distance: 0,
    },
  ],
  full: false,
  reasons: [],
  projects: [
    {
      project: "server",
      runner: "vitest",
      full: false,
      reasons: [],
      selected: [{ path: "src/a.test.ts", reason: "closure", estimatedMs: 120 }],
      kept: ["src/b.test.ts"],
      keptCount: 1,
      unknownDurations: 0,
    },
  ],
  shards: [
    {
      index: 1,
      count: 2,
      estimatedMs: 120,
      files: [{ project: "server", path: "src/a.test.ts" }],
    },
    { index: 2, count: 2, estimatedMs: 0, files: [] },
  ],
};

const text = (value: unknown) => JSON.stringify(value);

describe("readSelectManifest", () => {
  it("reads the plan ci select wrote", () => {
    expect(readSelectManifest(text(PLAN))).toEqual(PLAN);
  });

  it("reads a reason a newer ci select adds and a project's cwd", () => {
    const project = PLAN.projects[0] as SelectPlan["projects"][number];
    const later = {
      ...PLAN,
      projects: [
        {
          ...project,
          cwd: "packages/server",
          selected: [{ path: "src/a.test.ts", reason: "a-later-reason", estimatedMs: 1 }],
        },
      ],
    };
    expect(readSelectManifest(text(later))).toEqual(later);
  });

  it.each([
    ["{", "not JSON"],
    ["[]", "not a JSON object"],
    [text({ ...PLAN, format: "squeal-select/2" }), 'format is "squeal-select/2"'],
    [text({ ...PLAN, projects: undefined }), "not a squeal-select/1 plan"],
    [text({ ...PLAN, projects: [{ ...PLAN.projects[0], kept: "src/b.test.ts" }] }), "plan"],
    [text({ ...PLAN, projects: [{ ...PLAN.projects[0], kept: ["/abs/b.test.ts"] }] }), "plan"],
    [text({ ...PLAN, projects: [{ ...PLAN.projects[0], kept: ["../b.test.ts"] }] }), "plan"],
    [text({ ...PLAN, shards: [{ ...PLAN.shards[0], files: [{ project: 1 }] }] }), "plan"],
    [text({ ...PLAN, full: "false" }), "plan"],
    [text({ ...PLAN, to: null }), "plan"],
  ])("refuses %s with a reason", (manifest, reason) => {
    const read = readSelectManifest(manifest);
    expect(typeof read).toBe("string");
    expect(read).toContain(reason);
  });

  it("reads fractional estimates, as recorded durations give them, and refuses others", () => {
    const project = PLAN.projects[0] as SelectPlan["projects"][number];
    const [first, second] = PLAN.shards as [SelectPlan["shards"][0], SelectPlan["shards"][0]];
    const at = (estimatedMs: unknown) => ({
      ...PLAN,
      projects: [
        { ...project, selected: [{ path: "src/a.test.ts", reason: "closure", estimatedMs }] },
      ],
      shards: [{ ...first, estimatedMs }, second],
    });
    expect(readSelectManifest(text(at(44.098838)))).toEqual(at(44.098838));
    for (const bad of [-0.5, null, "1", 1e400]) {
      expect(readSelectManifest(text(at(bad)))).toContain("not a squeal-select/1 plan");
    }
    // Counts stay whole.
    expect(
      readSelectManifest(text({ ...PLAN, projects: [{ ...project, keptCount: 1.5 }] })),
    ).toContain("not a squeal-select/1 plan");
  });

  it("refuses shards that are not 1/n to n/n in order", () => {
    const [first, second] = PLAN.shards as [SelectPlan["shards"][0], SelectPlan["shards"][0]];
    for (const shards of [[second, first], [first, { ...second, count: 3 }], [first]]) {
      expect(readSelectManifest(text({ ...PLAN, shards }))).toMatch(/shards do not read/);
    }
  });
});
