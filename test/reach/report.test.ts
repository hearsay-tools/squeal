import { describe, expect, it } from "vitest";
import { formatImpact, SKILL_LINE } from "../../src/cli/reach-format.js";
import { buildReport, type ReportOptions } from "../../src/core/reach/report.js";
import type { ImpactSnapshot } from "../../src/core/reach/v3-types.js";
import { fakeGraph, MANUAL, NONE, record, SLOW, snapshot, testFile } from "./fixture.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-135): the `v: 3` report.
 * Facts and exact cuts, never one gateway per pair or a suggestion; the
 * text ends with the `/squeal:optimize` pointer. Rows 015-109 and 015-116's
 * invariants stay: manual groups and files without seconds are left out
 * of every share, absent paths are counted, and the proposals.
 */

const OPTIONS: ReportOptions = { paths: null, limit: null, command: "squeal", listed: 3 };
const report = (snap: ImpactSnapshot, options: Partial<ReportOptions> = {}) =>
  buildReport(snap, { ...OPTIONS, ...options });

describe("multi-path facts, no advice", () => {
  // a.test.ts reaches src/used.ts through the barrel and directly; setup reaches src/waits.ts.
  const graph = fakeGraph(
    {
      "test/a.test.ts": ["src/index.ts", "src/used.ts"],
      "test/b.test.ts": ["src/index.ts"],
      "src/index.ts": ["src/used.ts", "src/other.ts"],
      "test/setup.ts": ["src/waits.ts"],
    },
    { "": { files: ["test/setup.ts", "src/waits.ts"], roots: ["test/setup.ts"] } },
  );
  const closure = ["src/index.ts", "src/used.ts", "src/other.ts", "fixtures/x.json"];
  const a = testFile("test/a.test.ts", ["test/a.test.ts", ...closure], {
    seconds: 3,
    coverage: record(["src/used.ts"], ["src/index.ts", "src/other.ts"]),
  });
  const b = testFile("test/b.test.ts", ["test/b.test.ts", ...closure], {
    seconds: 1,
    coverage: record([], ["src/index.ts", "src/used.ts"]),
  });
  const snap = snapshot([a, b], {
    graph,
    barrels: ["src/index.ts"],
    inputs: { "test/a.test.ts": ["fixtures/**"] },
    edits: [
      { at: 10, paths: ["src/used.ts"] },
      { at: 20, paths: ["src/waits.ts"] },
      { at: 30, paths: ["fixtures/x.json"] },
    ],
  });
  const r = report(snap);
  const file = (path: string) => r.files.find((f) => f.path === path);

  it("is v: 3, with no single-path gateway, kind or suggestion", () => {
    expect(r.v).toBe(3);
    const json = JSON.stringify(r);
    for (const key of [
      '"gateways"',
      '"gateway"',
      '"suggestion"',
      '"note"',
      '"second"',
      '"kinds"',
    ]) {
      expect(json).not.toContain(key);
    }
  });

  it("keeps every route of a pair and the seconds a route alone reaches", () => {
    expect(file("src/used.ts")).toMatchObject({
      testFiles: 2,
      seconds: 4,
      mechanisms: { import: 4 },
      exclusive: { import: 4 },
      coverage: { called: 3, loadedOnly: 1 },
    });
    expect(file("src/waits.ts")).toMatchObject({
      mechanisms: { setup: 4 },
      exclusive: { setup: 4 },
      coverage: { outside: 4 },
    });
    expect(file("fixtures/x.json")).toMatchObject({
      testFiles: 2,
      mechanisms: { declared: 3, runtimeRead: 1 },
      exclusive: { declared: 3, runtimeRead: 1 },
    });
  });

  it("gives the window's seconds by group and by mechanism", () => {
    expect(r.window).toEqual({
      from: 10,
      to: 30,
      edits: 3,
      rerunSeconds: 12,
      editMomentSeconds: 12,
    });
    expect(r.groups).toContainEqual({
      name: "tests",
      at: "edit",
      inSuite: true,
      testFiles: 2,
      seconds: 4,
      editSeconds: 12,
      editShare: 1,
    });
    const bucket = (m: string) => r.buckets.find((x) => x.mechanism === m);
    expect(bucket("setup")).toMatchObject({ editSeconds: 4, exclusiveEditSeconds: 4 });
    expect(bucket("declared")).toMatchObject({ editSeconds: 3, exclusiveEditSeconds: 3 });
  });

  it("ranks exact cuts, a barrel node among them, by the seconds each saves alone", () => {
    expect(r.totalCuts).toBe(r.cuts.length);
    expect(r.cuts.map((c) => c.savedEditSeconds)).toEqual(
      [...r.cuts.map((c) => c.savedEditSeconds)].sort((x, y) => y - x),
    );
    expect(r.cuts).toContainEqual(
      expect.objectContaining({ kind: "declared-input", from: "fixtures/**", savedEditSeconds: 3 }),
    );
    // The barrel is not the only route from a.test.ts to src/used.ts, so cutting it saves only b's.
    expect(r.cuts).toContainEqual(
      expect.objectContaining({ kind: "import-node", from: "src/index.ts", barrel: true }),
    );
    expect(r.cuts.find((c) => c.from === "src/index.ts" && c.to === null)?.savedEditSeconds).toBe(
      1,
    );
  });

  it("writes facts only and ends with the /squeal:optimize pointer", () => {
    const text = formatImpact(r);
    expect(text).not.toMatch(/suggestion:|second gateway:|gateway:/);
    expect(text.endsWith(`\n${SKILL_LINE}\n`)).toBe(true);
    expect(text).toContain(
      "\nGroups:\n  tests (edit): 2 test files, 4 s; the window's edits re-ran 12 s, 100%\n",
    );
    expect(text).toContain("  setup: 4 s, 33%; alone 4 s, 33%\n");
    expect(text).toContain('declared input "fixtures/**": saves 3 s, 25% of the window');
    expect(text).toContain("import node src/index.ts (barrel): saves 1 s");
    expect(text).toContain(
      "  2. src/used.ts: 1 edit re-ran 4 s, 33% of the window's re-run seconds; one edit re-runs 2 test files, 4 s, 100% of the suite\n" +
        "     routes: import 4 s (alone 4 s); coverage: called 75%, loaded only 25%\n",
    );
  });
});

describe("limits, edits and seconds", () => {
  const files = ["src/a.ts", "src/b.ts", "src/c.ts"];
  const tests = [
    testFile("test/x.test.ts", ["test/x.test.ts", ...files], { seconds: 2 }),
    testFile("test/y.test.ts", ["test/y.test.ts", "src/a.ts"], { seconds: null }),
    testFile("test/s.test.ts", ["test/s.test.ts", "src/a.ts"], { seconds: 4, group: SLOW }),
    testFile("e2e/z.test.ts", ["e2e/z.test.ts", "src/a.ts"], { seconds: 50, group: MANUAL }),
  ];
  const edits = [
    { at: 10, paths: ["src/a.ts"] },
    { at: 20, paths: ["src/a.ts", "src/b.ts"] },
    { at: 30, paths: ["README.md"] },
  ];
  const snap = snapshot(tests, { edits, missing: ["README.md"] });
  const r = report(snap, { limit: 1 });

  it("lists --limit entries per part and counts the rest", () => {
    expect([r.files.length, r.moreFiles, r.totalFiles]).toEqual([1, 2, 3]);
    expect([r.byEdits.length, r.moreByEdits, r.totalByEdits]).toEqual([1, 1, 2]);
    expect([r.testFiles.length, r.moreTestFiles, r.totalTestFiles]).toEqual([1, 2, 3]);
  });

  it("leaves manual groups and files without seconds out of every share", () => {
    expect(r.suite).toEqual({
      testFiles: 3,
      seconds: 6,
      withoutSeconds: 1,
      withoutClosure: 0,
      leftOut: 1,
    });
    expect(r.files[0]).toMatchObject({ path: "src/a.ts", testFiles: 3, seconds: 6, share: 1 });
    expect(r.proposals).toContainEqual({ kind: "seconds", command: "squeal warmup", testFiles: 1 });
  });

  it("counts the window's seconds at the edit apart from the stop group's", () => {
    // Two edits re-ran x (2 s) and s (4 s); y has no seconds; s runs at stop.
    expect(r.window).toEqual({
      from: 10,
      to: 20,
      edits: 2,
      rerunSeconds: 12,
      editMomentSeconds: 4,
    });
    expect(r.files[0]).toMatchObject({ edits: 2, editSeconds: 12, editShare: 1 });
    expect(r.groups.find((g) => g.name === "nightly")).toEqual({
      name: "nightly",
      at: "manual",
      inSuite: false,
      testFiles: 1,
      seconds: 50,
      editSeconds: 100,
      editShare: 100 / 12,
    });
    expect(formatImpact(r)).toContain(
      "  nightly (manual, not in the suite): 1 test file, 50 s; the window's edits would re-run 100 s\n",
    );
  });

  it("reads import without edges, and counts no unrecorded path without a graph", () => {
    expect(r).toMatchObject({ edges: false, notRecorded: 0 });
    expect(r.files[0]?.mechanisms).toEqual({ import: 6 });
    expect(formatImpact(r)).toContain(
      "Import walks are not stored yet, so no import cut applies and setup files are not listed.",
    );
  });

  it("counts Vitest pairs no stored walk reaches as not recorded", () => {
    const graph = fakeGraph({ "test/x.test.ts": ["src/a.ts"], "src/a.ts": [] });
    const walked = report(snapshot(tests, { edits, graph }));
    // x's walk reaches src/a.ts only, so src/b.ts and src/c.ts are unwalked; y's and s's walks reach no source.
    expect(walked.notRecorded).toBe(4);
  });

  it("leaves paths with no bytes out of the lists and counts them", () => {
    const gone = report(snapshot(tests, { edits, missing: ["src/c.ts"] }));
    expect(gone.absent).toBe(1);
    expect(gone.files.map((f) => f.path)).not.toContain("src/c.ts");
    expect(formatImpact(gone)).toContain("1 path with no bytes in this worktree is left out");
  });
});

describe("cut flags", () => {
  const graph = fakeGraph({
    "test/x.test.ts": ["src/hub.ts"],
    "test/y.test.ts": ["src/hub.ts", "src/a.ts"],
    "src/hub.ts": ["src/a.ts"],
  });
  const tests = [
    testFile("test/x.test.ts", ["test/x.test.ts", "src/hub.ts", "src/a.ts"], { seconds: 2 }),
    testFile("test/y.test.ts", ["test/y.test.ts", "src/hub.ts", "src/a.ts"], {
      seconds: 3,
      group: SLOW,
    }),
  ];
  const snap = snapshot(tests, { graph, edits: [{ at: 1, paths: ["src/a.ts"] }] });
  const spec = {
    cuts: [{ from: "src/hub.ts", to: "src/a.ts" }],
    withoutInputs: [],
    groups: [{ name: "slow", at: "manual" as const }],
  };
  const r = report(snap, { spec });

  it("simulates every flag together and ranks no candidate", () => {
    expect(r.cuts).toEqual([]);
    expect(r.totalCuts).toBe(0);
    expect(r.simulation).toMatchObject({
      before: { windowSeconds: 5, editMomentSeconds: 2 },
      after: { windowSeconds: 0, editMomentSeconds: 0 },
      saved: { windowSeconds: 5, editMomentSeconds: 2 },
      testFiles: 2,
    });
  });

  it("writes the simulation in place of the cuts", () => {
    const text = formatImpact(r);
    expect(text).toContain(
      "Simulation of --cut src/hub.ts:src/a.ts --group slow=manual, applied together:\n" +
        "  the window's re-run seconds: 5 s -> 0 s, saves 5 s (100%)\n" +
        "  of them at the edit: 2 s -> 0 s, saves 2 s (100%)\n" +
        "  2 test files no longer re-run on some edit; saved seconds by coverage: called: unknown\n" +
        "  most saved on edits of: src/a.ts 5 s (2 test files)\n",
    );
    expect(text).not.toContain("Cuts");
  });
});

describe("named files", () => {
  const graph = fakeGraph({
    "test/a.test.ts": ["src/kit.ts"],
    "test/b.test.ts": ["src/kit.ts"],
    "test/c.test.ts": ["src/x.ts"],
    "src/kit.ts": ["src/x.ts"],
  });
  const tests = ["a", "b", "c"].map((n, i) =>
    testFile(`test/${n}.test.ts`, [`test/${n}.test.ts`, "src/kit.ts", "src/x.ts"], {
      seconds: i + 1,
      coverage: n === "c" ? record(["src/x.ts"]) : record([], ["src/kit.ts", "src/x.ts"]),
    }),
  );
  const snap = snapshot(tests, { graph, edits: [{ at: 1, paths: ["src/x.ts"] }] });

  it("gives each named file its mechanisms, cuts and test files, and a named path with none", () => {
    const r = report(snap, { paths: ["src/x.ts", "src/none.ts"], limit: 2 });
    const [x, none] = r.named ?? [];
    expect(x).toMatchObject({
      path: "src/x.ts",
      testFiles: 3,
      seconds: 6,
      edits: 1,
      editSeconds: 6,
      tests: [
        { path: "test/c.test.ts", seconds: 3, mechanisms: ["import"], coverage: "called" },
        { path: "test/b.test.ts", seconds: 2, mechanisms: ["import"], coverage: "loadedOnly" },
      ],
      moreTests: 1,
    });
    expect(x?.cuts[0]).toMatchObject({ kind: "import-edge", from: "src/kit.ts", to: "src/x.ts" });
    expect(x?.cuts[0]?.savedEditSeconds).toBe(3);
    expect(none).toMatchObject({ path: "src/none.ts", testFiles: 0, tests: [], cuts: [] });
    const text = formatImpact(r);
    expect(text).toContain(
      "src/x.ts: re-runs 100% of the suite: 3 test files, 6 s; 1 edit in the window re-ran 6 s, 100% of the window's re-run seconds\n" +
        "  routes: import 6 s (alone 6 s)\n" +
        "  coverage: called 50%, loaded only 50%\n" +
        "  cuts:\n" +
        "    import edge src/kit.ts -> src/x.ts: saves 3 s, 50% of the window's re-run seconds, 3 s per edit; 2 test files; loaded only 100%\n",
    );
    expect(text).toContain(
      "    test/c.test.ts  3 s  import  called\n    test/b.test.ts  2 s  import  loaded only\n" +
        "    … and 1 more test file; --offset 2 lists the next page, or --limit lists more.\n",
    );
    expect(text).toContain("src/none.ts: no test file of the suite re-runs on an edit of it.\n");
    // Review 0.1.779 B3: named views skip global ranking and must not print a false global no-cut line.
    expect(text).not.toContain("Cuts:");
  });

  it("omits global no-cut text for a named folder while showing its named file cuts (review 0.1.779 B3)", () => {
    const folder = report(snap, { paths: ["src"] });
    const text = formatImpact(folder);
    expect(text).not.toContain("Cuts:");
    expect(text).toContain(
      "  cuts:\n    import edge src/kit.ts -> src/x.ts: saves 3 s, 50% of the window's re-run seconds, 3 s per edit; 2 test files; loaded only 100%\n",
    );
  });

  it("scores a named file with no edits per edit of it", () => {
    const quiet = report(snapshot(tests, { graph }), { paths: ["src/x.ts"] });
    expect(quiet.named?.[0]?.cuts[0]).toMatchObject({
      savedEditSeconds: 0,
      savedEditShare: 0,
      savedPerEditSeconds: 3,
    });
  });

  it("drops absent runtime-probe paths from a named folder while keeping exact names (015-138)", () => {
    const withAbsent = testFile("test/a.test.ts", ["test/a.test.ts", "src/x.ts", "src/ghost.ts"], {
      seconds: 2,
    });
    const folder = report(snapshot([withAbsent], { missing: ["src/ghost.ts"] }), {
      paths: ["src"],
    });
    expect(folder.named?.map((f) => f.path)).toEqual(["src/x.ts"]);
    const exact = report(snapshot([withAbsent], { missing: ["src/ghost.ts"] }), {
      paths: ["src/ghost.ts"],
    });
    expect(exact.named?.map((f) => f.path)).toEqual(["src/ghost.ts"]);
  });
});

describe("coverage source and stale fallback", () => {
  const t = testFile("test/x.test.ts", ["test/x.test.ts", "src/a.ts"], { seconds: 2 });
  const old = { testFiles: 1, oldestAt: Date.UTC(2026, 10, 3), newestAt: Date.UTC(2026, 10, 3) };

  it("reads current, stale, mixed or none", () => {
    const fresh = testFile("test/x.test.ts", ["test/x.test.ts", "src/a.ts"], {
      coverage: record(["src/a.ts"]),
    });
    const stale = { ...fresh, coverageFresh: false };
    expect(report(snapshot([fresh])).coverageSource).toBe("current");
    expect(formatImpact(report(snapshot([fresh])))).toContain(
      "Coverage: on, read from each test file's record at its current inputs.\n",
    );
    expect(formatImpact(report(snapshot([t])))).toContain(
      "Coverage: on, and no test file has a record yet, so its pairs read no record.\n",
    );
    expect(report(snapshot([t])).coverageSource).toBe("none");
    expect(report(snapshot([stale], { staleCoverage: old })).coverageSource).toBe("stale");
    expect(report(snapshot([fresh, stale], { staleCoverage: old })).coverageSource).toBe("mixed");
  });

  it("does not claim every test file has a coverage record when only some do (review 0.1.779 S2)", () => {
    const called = testFile("test/a.test.ts", ["test/a.test.ts", "src/a.ts"], {
      seconds: 1,
      coverage: record(["src/a.ts"]),
    });
    const missing = testFile("test/b.test.ts", ["test/b.test.ts", "src/a.ts"], {
      seconds: 1,
      coverage: NONE,
    });
    const r = report(snapshot([called, missing]));
    expect(r.coverageSource).toBe("current");
    expect(r.files[0]?.coverage).toMatchObject({ called: 1, noRecord: 1 });
    const text = formatImpact(r);
    expect(text).toContain(
      "Coverage: on, read from available records at current inputs (1 test file without a record).\n",
    );
    expect(text).not.toContain("from each test file's record");
  });

  it("spans closures, walks and coverage in one stale summary", () => {
    const walks = {
      closures: 1,
      walks: 2,
      oldestAt: Date.UTC(2026, 10, 4),
      newestAt: Date.UTC(2026, 10, 5),
    };
    const r = report(snapshot([t], { stale: walks, staleCoverage: old }));
    expect(r.stale).toEqual({ ...walks, oldestAt: old.oldestAt, coverage: old });
    expect(report(snapshot([t], { staleCoverage: old })).stale).toEqual({
      closures: 0,
      walks: 0,
      oldestAt: old.oldestAt,
      newestAt: old.newestAt,
      coverage: old,
    });
    expect(formatImpact(r)).toContain(
      "Stale: this worktree has no closure, walk or coverage record at its current inputs for some test files, so 1 test file uses the newest stored closure and 2 test files use the newest stored import walk and 1 test file uses the newest stored coverage record, stored from 2026-11-03 to 2026-11-05; squeal start or squeal warmup refreshes them.",
    );
  });

  it("labels stale coverage a proxy while coverage is off, and still proposes it", () => {
    const stale = { ...t, coverage: record(["src/a.ts"]), coverageFresh: false };
    const r = report(snapshot([stale], { coverageOn: false, staleCoverage: old }));
    expect(r).toMatchObject({ coverage: "off", coverageSource: "stale" });
    expect(r.files[0]?.coverage.called).toBe(2);
    expect(r.proposals).toEqual([
      {
        kind: "coverage",
        keys: ['"coverage": { "enabled": true }'],
        command: "squeal warmup",
        stale: true,
      },
    ]);
    const text = formatImpact(r);
    expect(text).toContain(
      "Coverage is off; 1 test file read the newest coverage record stored at older inputs, a proxy: the code may have changed since.",
    );
    expect(text).toContain("not from older inputs' records, a proxy.");
  });
});

describe("proposals", () => {
  const t = testFile("test/x.test.ts", ["test/x.test.ts", "src/a.ts"], { seconds: 2 });

  it("is the whole answer while no test file has a recorded result", () => {
    const r = report(snapshot([{ ...t, seconds: null }]));
    expect(r).toMatchObject({ history: false, files: [], testFiles: [], cuts: [], groups: [] });
    expect(r.proposals).toEqual([{ kind: "warmup", command: "squeal warmup", testFiles: 3 }]);
    expect(report(snapshot([])).proposals).toEqual([
      { kind: "warmup", command: "squeal warmup", testFiles: 3 },
    ]);
    expect(report(snapshot([]), { listed: null }).proposals).toEqual([
      { kind: "start", command: "squeal start", runsMissing: false },
    ]);
  });

  it("proposes coverage while it is off, and the complexity key when that is off too", () => {
    expect(report(snapshot([t], { coverageOn: false })).proposals).toEqual([
      {
        kind: "coverage",
        keys: ['"coverage": { "enabled": true }'],
        command: "squeal warmup",
        stale: false,
      },
    ]);
    const both = report(snapshot([t], { coverageOn: false, complexityEnabled: false }));
    expect(both.proposals[0]).toMatchObject({
      keys: ['"coverage": { "enabled": true }', '"complexity": { "enabled": true }'],
    });
    expect(both.files[0]?.coverage.unknown).toBe(2);
    expect(formatImpact(both)).toContain("Coverage is off, so called reads unknown");
  });

  it("gives the no-record share, an older key's record included, and the forced run", () => {
    const u = testFile("test/u.test.ts", ["test/u.test.ts", "src/a.ts"], {
      seconds: 6,
      coverage: record(["src/a.ts"]),
    });
    const v = { ...u, ref: { project: "", path: "test/v.test.ts" }, coverageFresh: false };
    const r = report(snapshot([{ ...t, coverage: NONE }, u, v]));
    expect(r.proposals).toEqual([
      {
        kind: "records",
        command: "squeal run --all --force",
        retry: "squeal retry",
        testFiles: 2,
        share: 8 / 14,
        current: ["test/v.test.ts", "test/x.test.ts"],
        noResult: [],
      },
    ]);
    expect(r.files[0]?.coverage).toMatchObject({ called: 12, noRecord: 2 });
  });

  it("counts and names test files with no trusted closure, whose reach is not counted", () => {
    const r = report(snapshot([{ ...t, closure: null }]));
    expect(r).toMatchObject({ history: true, files: [], suite: { withoutClosure: 1 } });
    expect(formatImpact(r)).toContain(
      "1 test file has no import closure Squeal trusts at its current inputs, so its reach is not counted; its next run stores one.",
    );
    const two = report(
      snapshot([
        { ...t, closure: null },
        { ...t, closure: null },
      ]),
    );
    expect(formatImpact(two)).toContain(
      "2 test files have no import closure Squeal trusts at their current inputs, so their reach is not counted; their next runs store them.",
    );
  });

  it("reads unknown for pytest while coverage is on, and names the runner", () => {
    const p = testFile("tests/test_a.py", ["tests/test_a.py", "app/a.py"], { runner: "pytest" });
    const r = report(snapshot([p]));
    expect(r.unmeasured).toEqual(["pytest"]);
    expect(r.files[0]?.coverage.unknown).toBe(1);
    expect(r.proposals).toEqual([]);
    expect(formatImpact(r)).toContain("pytest gives no coverage records: its pairs read unknown.");
  });

  it("simulates a promoted manual group when the baseline automatic suite is empty or unmeasured (review 0.1.779 B2)", () => {
    const nightly = testFile("e2e/n.test.ts", ["e2e/n.test.ts", "src/a.ts"], {
      seconds: 5,
      group: MANUAL,
    });
    const promote = {
      cuts: [],
      withoutInputs: [],
      groups: [{ name: "nightly", at: "edit" as const }],
    };
    const manualOnly = report(snapshot([nightly], { edits: [{ at: 10, paths: ["src/a.ts"] }] }), {
      spec: promote,
      listed: 1,
    });
    expect(manualOnly.history).toBe(true);
    expect(manualOnly.groups).toContainEqual(
      expect.objectContaining({ name: "nightly", at: "manual", inSuite: false, editSeconds: 5 }),
    );
    expect(manualOnly.simulation).toMatchObject({
      before: { windowSeconds: 0, editMomentSeconds: 0 },
      after: { windowSeconds: 5, editMomentSeconds: 5 },
      saved: { windowSeconds: -5, editMomentSeconds: -5 },
    });
    expect(manualOnly.proposals).toEqual([]);
    const manualText = formatImpact(manualOnly);
    expect(manualText).toContain("Simulation of --group nightly=edit, applied together:\n");
    expect(manualText).toContain("  the window's re-run seconds: 0 s -> 5 s, adds 5 s\n");
    expect(manualText).not.toContain("no test file of this worktree has a recorded result");

    // Without --group, an all-manual recorded suite still reports its groups and does not propose warmup.
    const manualPlain = report(snapshot([nightly], { edits: [{ at: 10, paths: ["src/a.ts"] }] }), {
      listed: 1,
    });
    expect(manualPlain.history).toBe(true);
    expect(manualPlain.proposals).toEqual([]);
    expect(formatImpact(manualPlain)).toContain(
      "Cuts: none evaluated (no automatic test file in the suite).\n",
    );

    // Unmeasured automatic baseline + recorded manual group promoted with --group.
    const unmeasuredAuto = testFile("test/a.test.ts", ["test/a.test.ts", "src/a.ts"], {
      seconds: null,
    });
    const mixed = report(
      snapshot([unmeasuredAuto, nightly], { edits: [{ at: 10, paths: ["src/a.ts"] }] }),
      { spec: promote, listed: 2 },
    );
    expect(mixed.history).toBe(true);
    expect(mixed.simulation).toMatchObject({
      before: { windowSeconds: 0, editMomentSeconds: 0 },
      after: { windowSeconds: 5, editMomentSeconds: 5 },
      saved: { windowSeconds: -5, editMomentSeconds: -5 },
    });
    expect(mixed.proposals).toEqual([{ kind: "seconds", command: "squeal warmup", testFiles: 1 }]);
  });
});
