import { describe, expect, it } from "vitest";
import { simulateCuts } from "../../src/core/reach/cuts.js";
import { buildDeclaredIndex } from "../../src/core/reach/declared.js";
import { bucketFacts, fileFacts, groupFacts } from "../../src/core/reach/facts.js";
import { buildReachModel, pairMechanisms } from "../../src/core/reach/multi-path.js";
import { rankCandidateCuts } from "../../src/core/reach/rank.js";
import type { CoverageView } from "../../src/core/reach/types.js";
import {
  type CutSpec,
  type ImpactSnapshot,
  type ImpactTestFile,
  NO_CUT,
  type TestGroup,
} from "../../src/core/reach/v3-types.js";
import type { CheckMoment } from "../../src/core/types/check-groups.js";
import type { PolicyInputs } from "../../src/core/types/policy.js";
import { fakeGraph, record, testFile } from "./fixture.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-134): every route of a
 * (source, test file) pair is kept, and a cut removes a test file from a
 * source's reach only when no route is left. Cut flags apply together.
 */

const GROUPS: TestGroup[] = [
  { name: "tests", at: "edit" },
  { name: "slow", at: "stop" },
  { name: "nightly", at: "manual" },
];

function tf(
  path: string,
  closure: string[] | null,
  {
    group = "tests",
    seconds = 1,
    coverage = { kind: "unknown" } as CoverageView,
    ...rest
  }: Partial<Omit<ImpactTestFile, "group" | "ref">> & { group?: string; project?: string } = {},
): ImpactTestFile {
  const at = GROUPS.find((g) => g.name === group)?.at as CheckMoment;
  return {
    ...testFile(path, closure ?? [], { seconds, coverage, ...rest }),
    closure,
    inSuite: at !== "manual",
    group: { name: group, at },
    coverageFresh: false,
  };
}

function impact(
  testFiles: ImpactTestFile[],
  {
    graph = null as ImpactSnapshot["graph"],
    edits = [] as string[][],
    inputs = [] as PolicyInputs,
    barrels = [] as string[],
  } = {},
): ImpactSnapshot {
  const present = new Set(testFiles.flatMap((t) => [t.ref.path, ...(t.closure ?? [])]));
  for (const edit of edits) for (const path of edit) present.add(path);
  return {
    testFiles,
    testGroups: GROUPS,
    edits: edits.map((paths, at) => ({ at, paths })),
    coverage: { on: false, coverageEnabled: false, complexityEnabled: false },
    graph,
    modules: {
      barrel: (path) => barrels.includes(path),
      starTargets: () => new Set(),
      exportsValue: () => null,
      hasBytes: () => true,
    },
    declaredIndex: buildDeclaredIndex(
      inputs,
      present,
      testFiles.map((t) => t.ref.path),
    ),
    onStart: "lookup-only",
    stale: null,
    staleCoverage: null,
  };
}

const spec = (overrides: Partial<CutSpec>): CutSpec => ({ ...NO_CUT, ...overrides });
const T = "test/t.test.ts";
const U = "test/u.test.ts";

/** T reaches `src/s.ts` through `src/h.ts` and through `src/b.ts`; U only through `src/h.ts`. */
function twoChains() {
  const graph = fakeGraph({
    [T]: ["src/h.ts", "src/b.ts"],
    [U]: ["src/h.ts"],
    "src/h.ts": ["src/s.ts"],
    "src/b.ts": ["src/s.ts"],
    "src/s.ts": [],
  });
  return impact(
    [
      tf(T, [T, "src/h.ts", "src/b.ts", "src/s.ts"], { seconds: 10 }),
      tf(U, [U, "src/h.ts", "src/s.ts"], { seconds: 3 }),
    ],
    { graph, edits: [["src/s.ts"], ["src/s.ts"]], barrels: ["src/h.ts"] },
  );
}

describe("multi-path routes", () => {
  it("keeps every route of a pair: setup, import, declared, runtime read and child load", () => {
    const graph = fakeGraph(
      { [T]: ["src/s.ts"], "src/s.ts": [], "setup.ts": ["src/s.ts"] },
      { "": { files: ["setup.ts", "src/s.ts"], roots: ["setup.ts"] } },
    );
    const model = buildReachModel(
      impact(
        [
          tf(T, [T, "src/s.ts", "data/x.json"], {
            runtimeRead: new Set(["data/x.json"]),
            childProcess: new Set(["src/s.ts"]),
          }),
        ],
        { graph, inputs: ["data/**"] },
      ),
    );
    expect(pairMechanisms(model, 0, "src/s.ts")).toEqual(["setup", "import", "childProcess"]);
    expect(pairMechanisms(model, 0, "data/x.json")).toEqual(["declared", "runtimeRead"]);
    expect(pairMechanisms(model, 0, "setup.ts")).toEqual(["setup"]);
  });

  it("reads an unwalked closure (Jest, pytest) as import that no cut removes", () => {
    const snapshot = impact([tf(T, [T, "src/s.ts"], { runner: "jest", seconds: 4 })], {
      edits: [["src/s.ts"]],
    });
    const model = buildReachModel(snapshot);
    expect(pairMechanisms(model, 0, "src/s.ts")).toEqual(["import"]);
    const result = simulateCuts(model, spec({ cuts: [{ from: T, to: null }] }));
    expect(result.saved.windowSeconds).toBe(0);
  });

  it("splits a file's seconds by mechanism with the seconds each mechanism alone reaches", () => {
    const graph = fakeGraph(
      { [T]: ["src/s.ts"], [U]: ["src/s.ts"], "src/s.ts": [], "setup.ts": ["src/s.ts"] },
      { "": { files: ["setup.ts", "src/s.ts"], roots: ["setup.ts"] } },
    );
    const model = buildReachModel(
      impact(
        [tf(T, [T, "src/s.ts"], { seconds: 5 }), tf(U, [U], { seconds: 2, project: "other" })],
        { graph, edits: [["src/s.ts"]] },
      ),
    );
    const s = fileFacts(model).find((f) => f.path === "src/s.ts");
    expect(s).toMatchObject({
      testFiles: 1,
      seconds: 5,
      edits: 1,
      editSeconds: 5,
      mechanisms: { setup: 5, import: 5 },
      exclusive: {},
    });
  });
});

describe("simulateCuts", () => {
  it("keeps a test file selected while an alternate import path remains", () => {
    const model = buildReachModel(twoChains());
    expect(model).toBeDefined();
    const edge = simulateCuts(model, spec({ cuts: [{ from: "src/h.ts", to: "src/s.ts" }] }));
    // U loses its only route on both edits; T keeps src/b.ts.
    expect(edge.before).toEqual({ windowSeconds: 26, editMomentSeconds: 26 });
    expect(edge.saved).toEqual({ windowSeconds: 6, editMomentSeconds: 6 });
    expect(edge.testFiles).toBe(1);
    const both = simulateCuts(
      model,
      spec({
        cuts: [
          { from: "src/h.ts", to: null },
          { from: "src/b.ts", to: "src/s.ts" },
        ],
      }),
    );
    expect(both.saved.windowSeconds).toBe(26);
    expect(both.after.windowSeconds).toBe(0);
    expect(both.topFiles).toEqual([{ path: "src/s.ts", savedEditSeconds: 26, testFiles: 2 }]);
  });

  it("never removes a test file from its own edits", () => {
    const model = buildReachModel(
      impact([tf(T, [T, "src/s.ts"])], { graph: fakeGraph({ [T]: ["src/s.ts"] }), edits: [[T]] }),
    );
    expect(simulateCuts(model, spec({ cuts: [{ from: T, to: null }] })).saved.windowSeconds).toBe(
      0,
    );
  });

  it("cuts setup walks too, keeping an import route of the same pair", () => {
    const graph = fakeGraph(
      { [T]: ["src/s.ts"], [U]: [], "src/s.ts": [], "setup.ts": ["src/s.ts"] },
      { "": { files: ["setup.ts", "src/s.ts"], roots: ["setup.ts"] } },
    );
    const model = buildReachModel(
      impact([tf(T, [T, "src/s.ts"], { seconds: 5 }), tf(U, [U], { seconds: 2 })], {
        graph,
        edits: [["src/s.ts"]],
      }),
    );
    const result = simulateCuts(model, spec({ cuts: [{ from: "setup.ts", to: "src/s.ts" }] }));
    expect(result.saved.windowSeconds).toBe(2);
  });

  it("drops declared inputs with --without-input, keeping a runtime read of the same path", () => {
    const model = buildReachModel(
      impact(
        [
          tf(T, [T, "data/x.json"], { seconds: 5, runtimeRead: new Set(["data/x.json"]) }),
          tf(U, [U, "data/x.json"], { seconds: 2 }),
        ],
        { inputs: { "test/**": ["data/**"] }, edits: [["data/x.json"]] },
      ),
    );
    const result = simulateCuts(model, spec({ withoutInputs: ["data/**"] }));
    expect(result.saved.windowSeconds).toBe(2);
    expect(simulateCuts(model, spec({ withoutInputs: ["other/**"] })).saved.windowSeconds).toBe(0);
  });

  it("moves groups: pause, stop and commit leave the window and cut the edit moment; manual cuts both", () => {
    const model = buildReachModel(
      impact(
        [
          tf(T, [T, "src/s.ts"], { seconds: 10 }),
          tf(U, [U, "src/s.ts"], { seconds: 3, group: "slow" }),
          tf("test/n.test.ts", null, { seconds: 50, group: "nightly" }),
        ],
        { edits: [["src/s.ts"]] },
      ),
    );
    const base = simulateCuts(model, NO_CUT);
    expect(base.before).toEqual({ windowSeconds: 13, editMomentSeconds: 10 });
    expect(base.saved).toEqual({ windowSeconds: 0, editMomentSeconds: 0 });
    for (const at of ["pause", "stop", "commit"] as const) {
      const moved = simulateCuts(model, spec({ groups: [{ name: "tests", at }] }));
      expect(moved.after).toEqual({ windowSeconds: 13, editMomentSeconds: 0 });
    }
    const manual = simulateCuts(model, spec({ groups: [{ name: "tests", at: "manual" }] }));
    expect(manual.saved).toEqual({ windowSeconds: 10, editMomentSeconds: 10 });
    const slow = simulateCuts(model, spec({ groups: [{ name: "slow", at: "edit" }] }));
    expect(slow.saved).toEqual({ windowSeconds: 0, editMomentSeconds: -3 });
    expect(() => simulateCuts(model, spec({ groups: [{ name: "nope", at: "edit" }] }))).toThrow(
      /nope/,
    );
  });

  it("applies cuts and group moves together without counting a test file twice", () => {
    const model = buildReachModel(twoChains());
    const result = simulateCuts(
      model,
      spec({
        cuts: [{ from: "src/h.ts", to: "src/s.ts" }],
        groups: [{ name: "tests", at: "manual" }],
      }),
    );
    expect(result.saved.windowSeconds).toBe(26);
  });

  it("splits saved seconds by the strongest coverage state of the pairs one edit drops", () => {
    const graph = fakeGraph({ [T]: ["src/h.ts"], "src/h.ts": ["src/a.ts", "src/b.ts"] });
    const model = buildReachModel(
      impact(
        [
          tf(T, [T, "src/h.ts", "src/a.ts", "src/b.ts"], {
            seconds: 4,
            coverage: record(["src/b.ts"], ["src/a.ts", "src/h.ts"]),
          }),
        ],
        { graph, edits: [["src/b.ts", "src/a.ts"], ["src/a.ts"]] },
      ),
    );
    const result = simulateCuts(model, spec({ cuts: [{ from: "src/h.ts", to: null }] }));
    expect(result.saved.windowSeconds).toBe(8);
    expect(result.byCoverage.windowSeconds).toMatchObject({ called: 4, loadedOnly: 4 });
    expect(result.byCoverage.editMomentSeconds).toMatchObject({ called: 4, loadedOnly: 4 });
  });
});

describe("rankCandidateCuts", () => {
  it("ranks exact edge, node and declared-input cuts by the window seconds they save", () => {
    const snapshot = twoChains();
    const model = buildReachModel(snapshot);
    const cuts = rankCandidateCuts(model);
    // Three cuts save U's 6 s: the node, its edge to the edited file, and U's own import of it.
    expect(cuts.map((c) => c.savedEditSeconds)).toEqual([6, 6, 6]);
    expect(cuts.find((c) => c.kind === "import-node")).toMatchObject({
      from: "src/h.ts",
      barrel: true,
      testFiles: 1,
    });
    expect(cuts.find((c) => c.from === U)).toMatchObject({ kind: "import-edge", to: "src/h.ts" });
    expect(cuts.find((c) => c.kind === "import-edge" && c.from === "src/h.ts")).toMatchObject({
      to: "src/s.ts",
      savedEditSeconds: 6,
    });
    expect(cuts.find((c) => c.from === "src/b.ts")).toBeUndefined();
    for (const cut of cuts) expect(cut.savedEditShare).toBeCloseTo(cut.savedEditSeconds / 26);
  });

  it("ranks firing declared inputs", () => {
    const model = buildReachModel(
      impact([tf(T, [T, "data/x.json"], { seconds: 5 })], {
        inputs: ["data/**"],
        edits: [["data/x.json"]],
      }),
    );
    expect(rankCandidateCuts(model)).toEqual([
      expect.objectContaining({
        kind: "declared-input",
        from: "data/**",
        tests: [null],
        savedEditSeconds: 5,
        savedPerEditSeconds: 5,
      }),
    ]);
  });

  it("with no edits, scores one edit of each top reach file per edit", () => {
    const snapshot = { ...twoChains(), edits: [] };
    const cuts = rankCandidateCuts(buildReachModel(snapshot));
    expect(cuts.length).toBeGreaterThan(0);
    for (const cut of cuts) expect(cut.savedEditSeconds).toBe(0);
    expect(cuts[0]?.savedPerEditSeconds).toBeGreaterThan(0);
  });
});

describe("groups and buckets", () => {
  it("states each group's cost and each mechanism's exclusive share, with broad readers apart", () => {
    const outside = Array.from({ length: 10 }, (_, i) => `src/m${i}.ts`);
    const model = buildReachModel(
      impact(
        [
          tf(T, [T, "src/s.ts"], { seconds: 10 }),
          tf("test/daemon/d.test.ts", ["test/daemon/d.test.ts", ...outside], {
            seconds: 6,
            runtimeRead: new Set(outside),
          }),
          tf(U, [U, "package.json"], {
            seconds: 2,
            group: "slow",
            runtimeRead: new Set(["package.json"]),
          }),
        ],
        {
          graph: fakeGraph({ [T]: ["src/s.ts"], "test/daemon/d.test.ts": [], [U]: [] }),
          edits: [["src/s.ts"], ["src/m0.ts", "package.json"]],
        },
      ),
    );
    expect(groupFacts(model)).toEqual([
      {
        name: "tests",
        at: "edit",
        inSuite: true,
        testFiles: 2,
        seconds: 16,
        editSeconds: 16,
        editShare: 16 / 18,
      },
      {
        name: "slow",
        at: "stop",
        inSuite: true,
        testFiles: 1,
        seconds: 2,
        editSeconds: 2,
        editShare: 2 / 18,
      },
      {
        name: "nightly",
        at: "manual",
        inSuite: false,
        testFiles: 0,
        seconds: 0,
        editSeconds: 0,
        editShare: 0,
      },
    ]);
    const buckets = new Map(bucketFacts(model).map((b) => [b.mechanism, b]));
    expect(buckets.get("import")).toMatchObject({ editSeconds: 10, exclusiveEditSeconds: 10 });
    expect(buckets.get("runtimeRead")).toMatchObject({
      editSeconds: 8,
      exclusiveEditSeconds: 8,
      observers: [
        {
          mode: "broad test reader",
          group: "test/daemon/d.test.ts",
          testFiles: 1,
          editSeconds: 6,
          editShare: 6 / 18,
        },
        {
          mode: "observed path",
          group: "package.json",
          testFiles: 1,
          editSeconds: 2,
          editShare: 2 / 18,
        },
      ],
    });
  });
});
