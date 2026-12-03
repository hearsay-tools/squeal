import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { createRunnerSet } from "../../src/core/daemon/runner-set.js";
import { listingGap, listsInFull, RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { groupPolicy, nodeTestGroup } from "../scheduler/group-lanes-fixture.js";

/*
 * Issues 117 and 348 (row 011-485): which projects a composite listing
 * holds in full (`listsInFull`), so the scheduler retires the stored files
 * it no longer lists. A shut member answers its cached listing, which may
 * be stale: it is a gap, never a complete listing of that member's
 * projects. A project an open member's set removed is listed in full (it
 * has no files), also beside a deferred member not listed yet.
 */

/** A member named `name` over `project`, its listing `files()`. */
function fake(name: string, project: string, files: () => readonly string[]): RunnerAdapter {
  return {
    name,
    adapterVersion: `${name}-1`,
    traits: NO_TRAITS,
    invalidate: async () => ({ recreatedProjects: [] }),
    affected: async () => ({ direct: [], transitive: [] }),
    closure: async (testFile) => ({ testFile, paths: [testFile.path] }),
    enumerate: async () => [],
    testFiles: async () => files().map((path) => ({ project, path })),
    environment: async () => [
      {
        project,
        runnerName: name,
        runnerVersion: "1.0.0",
        adapterVersion: `${name}-1`,
        resolvedConfig: "{}",
        files: [],
      },
    ],
    run: async () => {
      throw new Error("not run here");
    },
    close: async () => {},
  };
}

/** A remote's dormancy, woken by `wake`. */
function dormancy() {
  let woken = false;
  return {
    dormant: () => !woken,
    wake: () => {
      woken = true;
    },
  };
}

const ref = (project: string, path: string): TestFileRef => ({ project, path });

describe("a composite listing's gap (row 011-485)", () => {
  it("a shut member's cached listing is a gap: its gone file is kept, the open member's retired", async () => {
    const gate = new RunnerGate(() => DEFAULT_POLICY);
    gate.attachRemote({ dormancy: dormancy() });
    let jestFiles = ["j/a.test.js", "j/b.test.js"];
    // A member no gate shuts, as an open runner beside the shut one.
    const other = fake("other", "v", () => ["v/a.test.ts"]);
    const jest = fake("jest", "j", () => jestFiles);
    const composite = createCompositeRunner([other, jest], [], gate);
    expect(gate.shut("jest"), "a dormant remote shuts Jest").toBe(true);

    // A request holds it open: it lists, and the composite caches that listing.
    const hold = gate.hold(["vitest"]);
    const open = await composite.testFiles();
    expect(listingGap(open), "every member listed").toBeNull();
    hold.release();
    expect(gate.shut("jest")).toBe(true);

    jestFiles = ["j/a.test.js"];
    const listed = await composite.testFiles();
    expect(
      listed.map((f) => f.path),
      "the shut member answers its cache",
    ).toContain("j/b.test.js");
    expect(listingGap(listed)?.runners).toEqual(["jest"]);
    expect(listsInFull(listed, ref("j", "j/c.test.js")), "not a complete listing of j").toBe(false);
    expect(listsInFull(listed, ref("v", "v/gone.test.ts")), "the open member's").toBe(true);
  });

  it("a project an open member's set removed is listed in full beside an unlisted deferred member", async () => {
    const checks: CheckGroup[] = [
      { name: "unit", runner: "vitest", at: "manual" },
      nodeTestGroup("n", "edit"),
    ];
    const policy: Policy = { ...DEFAULT_POLICY, ...groupPolicy({ checks }) };
    const gate = new RunnerGate(() => policy);
    let entries = ["keep", "gone"];
    const set = createRunnerSet(
      () => entries.map((name) => ({ name })),
      (entry) => fake("node-test", entry.name, () => [`${entry.name}/a.test.mjs`]),
    );
    const vitest = fake("vitest", "v", () => ["v/a.test.ts"]);
    const composite = createCompositeRunner([vitest], [set], gate);
    expect(gate.shut("vitest"), "D1 defers Vitest at manual").toBe(true);

    const first = await composite.testFiles();
    expect(listingGap(first)?.runners).toEqual(["vitest"]);
    expect(listsInFull(first, ref("gone", "gone/b.test.mjs"))).toBe(true);
    expect(listsInFull(first, ref("v", "v/a.test.ts")), "Vitest's files are kept").toBe(false);

    entries = ["keep"];
    await composite.invalidate([{ path: "squeal.config.json", kind: "change" }]);
    const listed = await composite.testFiles();
    expect(listed.map((f) => f.project)).toEqual(["keep"]);
    expect(listsInFull(listed, ref("gone", "gone/a.test.mjs")), "the removed project").toBe(true);
    expect(listsInFull(listed, ref("keep", "keep/b.test.mjs"))).toBe(true);
    expect(listsInFull(listed, ref("v", "v/a.test.ts")), "Vitest's files are kept").toBe(false);

    // The name back again: its runner lists it.
    entries = ["keep", "gone"];
    await composite.invalidate([{ path: "squeal.config.json", kind: "change" }]);
    const again = await composite.testFiles();
    expect(again.map((f) => f.project)).toEqual(["keep", "gone"]);
    expect(listsInFull(again, ref("gone", "gone/b.test.mjs"))).toBe(true);
  });
});
